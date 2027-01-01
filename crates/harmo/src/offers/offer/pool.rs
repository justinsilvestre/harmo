//! The hypotheses from which readings are offered for a moment.

use crate::engine::decision::{Decided, Kept};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::beat::{BEAT_LEVEL, end_after};
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::chord_span;
use crate::offers::offer::common_chord::{PIVOT_WINDOW, TurnsBy};
use crate::offers::order::six_fours::{CadentialOn, cadential_at};
use crate::theory::key::Key;
use crate::theory::label::Label;
use chord_bass::Basses;
use futures::Turns;
pub use futures::{ChordEnd, Futures};
use judge::{Judged, Reading, Span, judge};
use reasons::{LeftOut, Offered, telling};
pub use shared::SharedPools;
use std::ops::Range;
use std::sync::Arc;

pub mod chord_bass;
pub mod entering_bass;
pub mod futures;
mod judge;
mod key_in_play;
pub mod leading_bass;
pub mod member_bass;
mod reach;
pub mod reasons;
mod shared;
pub mod tonic_pedal;

/// Whether diagnosis is on: `HARMO_OFFER_CLASSES` is set.
fn diagnosing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("HARMO_OFFER_CLASSES").is_some())
}

/// Returns the states held after the last slice heard, in the order they were stored, if any.
fn states_held(heard: &Heard) -> Option<Vec<KeyHypothesisId>> {
    let held: Vec<KeyHypothesisId> = heard.latest_beam()?.iter().collect();
    (!held.is_empty()).then_some(held)
}

/// Returns the states held at the moment's slice that lead to a state held after the last slice heard, in the
/// order they were stored, with their futures.
pub fn states_at_moment(heard: &Heard) -> Option<(Vec<KeyHypothesisId>, Arc<Futures>)> {
    let held = states_held(heard)?;
    let futures = heard.shared_pools().futures.get_or_build(heard, |from| Futures::of(heard, from, &held));
    Some((futures.states_at(heard), futures))
}

/// Puts the readings in another order, the same for the same seed (`OfferConfig::pool_order`).
fn permute(readings: &mut [Judged], seed: u64) {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for last in (1..readings.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        readings.swap(last, (state % (last as u64 + 1)) as usize);
    }
}

/// Returns the reading each hypothesis of the pool gives the moment in its own history, with the span of its
/// chord there and the members heard in it.
fn own_readings(heard: &Heard, states: &[KeyHypothesisId]) -> Vec<Reading> {
    let now = heard.now();
    let own = |&hypothesis: &KeyHypothesisId| {
        let (label, segment) = (heard.reading_at(hypothesis, now)?, heard.segment_at(hypothesis, now)?);
        let (start, end) = chord_span(heard, (hypothesis, None), &segment);
        let members = segment.heard.members_heard;
        let span = Span { start, latest_start: start, end, members, key_in_play: None };
        Some(Reading { hypothesis, label, spans: vec![span], over_pedal: None, goes_on_from: None })
    };
    states.iter().filter_map(own).collect()
}

/// Returns the readings each state of the pool gives the moment along its futures (`futures`): its chord, from
/// the earliest slice at which a history that came to the state began it, to where it ends on each future, named
/// as it is named there.
fn readings_along(heard: &Heard, states: &[KeyHypothesisId], futures: &Futures) -> Vec<Reading> {
    let now = heard.now();
    let mut readings: Vec<Reading> = Vec::with_capacity(states.len());
    for &hypothesis in states {
        let own = heard.reading_at(hypothesis, now);
        let (Some(own), Some(segment)) = (own, heard.segment_at(hypothesis, now)) else { continue };
        let ends = match heard.segment(hypothesis).heard.start == segment.heard.start {
            true => futures.chord_ends(heard, hypothesis),
            false => {
                let end = chord_span(heard, (hypothesis, None), &segment).1;
                let members = segment.heard.members_heard;
                let key_in_play = futures.tonics_through(hypothesis).hold(own.key.tonic);
                vec![ChordEnd { end, members, label: own, key_in_play }]
            }
        };
        let (start, latest_start) = futures.starts(hypothesis);
        let mut labels: Vec<Label> = Vec::new();
        for end in &ends {
            if !labels.contains(&end.label) {
                labels.push(end.label);
            }
        }
        for label in labels {
            let here = ends.iter().filter(|end| end.label == label);
            let span = |end: &ChordEnd| Span {
                start,
                latest_start,
                end: end.end.max(now),
                members: end.members,
                key_in_play: Some(end.key_in_play),
            };
            let mut spans = Vec::with_capacity(ends.len());
            spans.extend(here.map(span));
            readings.push(Reading { hypothesis, label, spans, over_pedal: None, goes_on_from: None });
        }
    }
    readings
}

/// A reading that a hypothesis gives the moment and the pool does not offer from it, with why.
pub type PoolLeftOut = ((KeyHypothesisId, Label), LeftOut);

/// What the notes and the keys in play tell of the readings that the hypotheses of a pool give the moment.
struct Told {
    readings: Kept<(KeyHypothesisId, Label), Offered>,
    left_out: Vec<PoolLeftOut>,
    /// With futures: for each history of the pool, the members of its chord at the moment heard
    /// along each future on which it is offered.
    members: FastHashMap<(KeyHypothesisId, Label), Range<u32>>,
    /// Where `members` finds them, those of one history after those of another.
    along: Vec<u8>,
    /// For diagnosis only (`HARMO_OFFER_CLASSES`): for each history of the pool and its reading, whether the chord
    /// began earlier in a history that left the same state than in its own (`.0`), and whether the notes bear it
    /// out only over that longer span, not over its own (`.1`).
    extended: FastHashMap<(KeyHypothesisId, Label), (bool, bool)>,
}

impl Told {
    /// Returns what is told by a decision that kept some readings and left out others.
    fn of(
        heard: &Heard,
        Decided { kept, left_out }: Decided<Judged, Offered, LeftOut>,
        along_futures: bool,
    ) -> Told {
        let (mut members, mut along) = (FastHashMap::default(), Vec::new());
        members.reserve(if along_futures { kept.iter().len() } else { 0 });
        let mut extended = FastHashMap::default();
        for (judged, _) in kept.iter() {
            let id = (judged.reading.hypothesis, judged.reading.label);
            if diagnosing() {
                extended.insert(id, judged.extension(heard));
            }
            if along_futures {
                let first = along.len() as u32;
                along.extend(judged.spans_offered().map(|span| span.members));
                members.insert(id, first..along.len() as u32);
            }
        }
        let named = |judged: Judged| (judged.reading.hypothesis, judged.reading.label);
        let mut left_out: Vec<PoolLeftOut> =
            left_out.into_iter().map(|(judged, why)| (named(judged), why)).collect();
        let mut readings = kept.map(named);
        // Both lists still take the room of every reading judged, and many moments are kept at once.
        readings.shrink_to_fit();
        left_out.shrink_to_fit();
        Told { readings, left_out, members, along, extended }
    }

    /// Judges the readings of the moment by the notes heard, in the order `order` puts them in.
    fn judged(heard: &Heard, readings: Vec<Reading>, along_futures: bool, order: Option<u64>) -> Told {
        let mut judged = judge(heard, readings);
        if let Some(seed) = order {
            permute(&mut judged, seed ^ heard.now() as u64);
        }
        let decided = Decided::each(judged, |judged| {
            telling(judged.outcomes()).expect("a reading has a span over which its chord is heard")
        });
        Told::of(heard, decided, along_futures)
    }

    /// Whether another tells the same.
    #[cfg(debug_assertions)]
    fn is_same(&self, other: &Told) -> bool {
        let left_out = |told: &Told| -> Vec<String> {
            let why = |why: &LeftOut| match why {
                LeftOut::KeyNotInPlay { in_play, .. } => format!("{in_play:?}"),
                _ => format!("{why:?}"),
            };
            told.left_out.iter().map(|(reading, left_out)| format!("{reading:?} {}", why(left_out))).collect()
        };
        let kept = |told: &Told| format!("{:?}", told.readings.iter().collect::<Vec<_>>());
        kept(self) == kept(other)
            && left_out(self) == left_out(other)
            && (&self.members, &self.along) == (&other.members, &other.along)
    }
}

/// The spans of the chords of a moment's readings, those of one reading after those of the one before. A moment may have a hundred
/// thousand, but few that differ, so each of those is kept once.
struct SpansOnce {
    each: Vec<Span>,
    /// The place of each span in `each`.
    places: Vec<u32>,
}

impl SpansOnce {
    fn of(readings: &[Reading]) -> SpansOnce {
        let mut places: Vec<u32> = Vec::with_capacity(readings.iter().map(|one| one.spans.len()).sum());
        let mut each: Vec<Span> = Vec::new();
        let mut place_of: FastHashMap<Span, u32> = FastHashMap::default();
        let mut before = 0;
        for reading in readings {
            let first = places.len();
            for (at, span) in reading.spans.iter().enumerate() {
                // Many readings share their spans with the one before, in the same order.
                let same = places[..first].get(before + at).copied();
                let place = same.filter(|&same| each[same as usize] == *span).unwrap_or_else(|| {
                    *place_of.entry(*span).or_insert_with(|| {
                        each.push(*span);
                        each.len() as u32 - 1
                    })
                });
                places.push(place);
            }
            before = first;
        }
        each.shrink_to_fit();
        SpansOnce { each, places }
    }

    fn iter(&self) -> impl Iterator<Item = &Span> {
        self.places.iter().map(|&place| &self.each[place as usize])
    }
}

/// The readings that the hypotheses give a moment along their futures, with what the notes tell of them once the music has gone on
/// far enough that what comes later changes nothing (`Reach`).
pub struct ToldForGood {
    readings: Vec<(KeyHypothesisId, Label, usize)>,
    spans: SpansOnce,
    /// The cadential six-fours at the moment. How far they are followed depends on the bass.
    cadential: CadentialOn,
    told: Arc<Told>,
}

impl ToldForGood {
    fn is_of(&self, readings: &[Reading], cadential: &CadentialOn) -> bool {
        let named = readings.iter().map(|one| (one.hypothesis, one.label, one.spans.len()));
        self.readings.len() == readings.len()
            && self.cadential == *cadential
            && self.readings.iter().copied().eq(named)
            && self.spans.iter().eq(readings.iter().flat_map(|one| &one.spans))
    }
}

/// The hypotheses from which readings are offered for a moment, each with the reading it gives the moment and why it is
/// offered, in the order they were stored: no score orders them.
pub struct OfferPool {
    told: Arc<Told>,
    /// The last slice heard.
    last: usize,
    /// The futures of every history of the pool (`futures`), for the pool of the states at the moment.
    futures: Option<Arc<Futures>>,
    /// The keys that the futures turn to soon after the moment (`turns`), as found so far.
    turns: Turns,
}

impl OfferPool {
    /// Returns the pool of the states held after the last slice heard, each with its own reading of the moment, less
    /// the readings the notes do not bear out, or `None` if no state is held there.
    pub fn heard(heard: &Heard) -> Option<Arc<OfferPool>> {
        OfferPool::shared(heard, None)
    }

    /// Returns the pool from which `config` offers the readings of the moment heard: the states held at the moment's
    /// slice that lead to a state held after the last slice heard, each with every way the music went on from it
    /// (`futures`), less the readings the notes do not bear out.
    pub fn for_offers(heard: &Heard, config: &OfferConfig) -> Option<Arc<OfferPool>> {
        let _unscored = crate::engine::unscored::forbid(true);
        OfferPool::shared(heard, Some(config))
    }

    /// Returns what `for_offers` returns, but does not keep it: the readers of the moment ask for another's.
    pub fn for_offers_once(heard: &Heard, config: &OfferConfig) -> Option<Arc<OfferPool>> {
        let _unscored = crate::engine::unscored::forbid(true);
        let (slices, now, last) = heard.identity();
        let kept = heard.shared_pools().pools.get(&(slices, now, last, true, config.pool_order));
        kept.unwrap_or_else(|| OfferPool::gathered(heard, Some(config)).map(Arc::new))
    }

    /// Returns the pool gathered for the music heard, built once for the readers of a moment that ask for it together.
    fn shared(heard: &Heard, config: Option<&OfferConfig>) -> Option<Arc<OfferPool>> {
        let (slices, now, last) = heard.identity();
        let key = (slices, now, last, config.is_some(), config.and_then(|config| config.pool_order));
        let gather = || OfferPool::gathered(heard, config).map(Arc::new);
        heard.shared_pools().pools.get_or_build(key, gather)
    }

    /// Gathers the pool from which `config` offers readings, or without it, that of the states held after the last slice heard.
    fn gathered(heard: &Heard, config: Option<&OfferConfig>) -> Option<OfferPool> {
        let (told, futures) = match config {
            Some(config) => {
                let (states, futures) = states_at_moment(heard)?;
                let readings = readings_along(heard, &states, &futures);
                let told = match config.pool_order.is_none() && !diagnosing() {
                    true => OfferPool::told(heard, readings),
                    false => Arc::new(Told::judged(heard, readings, true, config.pool_order)),
                };
                (told, Some(futures))
            }
            None => {
                let readings = own_readings(heard, &states_held(heard)?);
                (Arc::new(Told::judged(heard, readings, false, None)), None)
            }
        };
        Some(OfferPool { told, last: heard.last(), futures, turns: Turns::default() })
    }

    /// Returns what the notes tell of the readings that the hypotheses give the moment along their futures. Where the same readings
    /// were judged before with less music heard after the moment, and that was enough to tell, they aren't judged again.
    fn told(heard: &Heard, readings: Vec<Reading>) -> Arc<Told> {
        let (slices, now) = (heard.slices(), heard.now());
        let judged = |readings| Arc::new(Told::judged(heard, readings, true, None));
        let ends = readings.iter().flat_map(|one| &one.spans).map(|span| span.end);
        let end = ends.fold(end_after(slices, now, BEAT_LEVEL) - 1, usize::max);
        let shared = heard.shared_pools();
        if !shared.reach(heard).is_told(end, heard.last()) {
            return judged(readings);
        }
        let (key, cadential) = ((heard.music().0, now), cadential_at(slices, now));
        let kept = shared.told_for_good.read_again(&key);
        if let Some(kept) = kept.filter(|kept| kept.is_of(&readings, &cadential)) {
            #[cfg(debug_assertions)]
            assert!(kept.told.is_same(&judged(readings)), "what comes later changes what is told");
            return Arc::clone(&kept.told);
        }
        let named = readings.iter().map(|one| (one.hypothesis, one.label, one.spans.len())).collect();
        let spans = SpansOnce::of(&readings);
        let told = judged(readings);
        let kept = ToldForGood { readings: named, spans, cadential, told: Arc::clone(&told) };
        shared.told_for_good.keep(key, Arc::new(kept));
        told
    }

    /// Returns the hypotheses of the pool, in its order.
    pub fn hypotheses(&self) -> impl Iterator<Item = KeyHypothesisId> + '_ {
        self.read_hypotheses().map(|(hypothesis, _)| hypothesis)
    }

    /// Returns each reading of the pool, in its order, with its hypothesis and why it is offered from it.
    pub fn readings(&self) -> impl Iterator<Item = &((KeyHypothesisId, Label), Offered)> + '_ {
        self.told.readings.iter()
    }

    /// The readings that the pool does not offer, each with its hypothesis and why.
    pub fn left_out(&self) -> impl Iterator<Item = PoolLeftOut> + '_ {
        // What was told for good was told when less music had been heard.
        self.told.left_out.iter().map(|&(reading, why)| match why {
            LeftOut::KeyNotInPlay { in_play, .. } => {
                (reading, LeftOut::KeyNotInPlay { in_play, until: self.last })
            }
            _ => (reading, why),
        })
    }

    /// Returns each hypothesis of the pool, in its order, with the reading it gives the moment.
    pub fn read_hypotheses(&self) -> impl Iterator<Item = (KeyHypothesisId, Label)> + '_ {
        self.told.readings.iter().map(|(reading, _)| *reading)
    }

    /// With futures, the members of the chord that a history of the pool gives the moment with
    /// a reading, heard by the report point along each of its futures that the notes bear out.
    pub fn members_heard(&self, hypothesis: KeyHypothesisId, label: Label) -> Option<&[u8]> {
        self.futures.as_ref()?;
        let Range { start, end } = self.told.members.get(&(hypothesis, label))?.clone();
        Some(&self.told.along[start as usize..end as usize])
    }

    /// For diagnosis: whether the chord of a history's reading began earlier in a history that left its state, and
    /// whether the notes bear it out only over that longer span (`extended`).
    pub fn extended(&self, hypothesis: KeyHypothesisId, label: Label) -> (bool, bool) {
        self.told.extended.get(&(hypothesis, label)).copied().unwrap_or_default()
    }

    /// Whether the notes bore out no reading of the moment, so that every reading in play was kept (diagnosis).
    pub fn none_borne_out(&self) -> bool {
        self.told.readings.iter().any(|(_, why)| matches!(why, Offered::NoneBorneOut))
    }

    /// The futures of the histories of the pool, if it has them.
    pub fn futures(&self) -> Option<&Futures> {
        self.futures.as_deref()
    }

    /// Whether the pool has futures.
    pub fn has_futures(&self) -> bool {
        self.futures.is_some()
    }

    /// With futures, the keys other than `key` that those of a history of the pool turn to within
    /// `PIVOT_WINDOW` of the moment (`Futures::turns`).
    pub fn turns(&self, heard: &Heard, hypothesis: KeyHypothesisId, key: Key) -> Vec<Key> {
        let until = heard.slices()[heard.now()].start + PIVOT_WINDOW;
        let futures = self.futures.as_ref();
        futures.map_or(vec![], |futures| futures.turns(heard, (hypothesis, key), until, &self.turns))
    }

    /// With futures, the chord by which one of them turns to a key that `turns` gives.
    pub fn turns_by(
        &self,
        heard: &Heard,
        (hypothesis, key): (KeyHypothesisId, Key),
        to: Key,
    ) -> Option<TurnsBy> {
        let until = heard.slices()[heard.now()].start + PIVOT_WINDOW;
        self.futures.as_ref()?.turns_by(heard, ((hypothesis, key), to), until, &self.turns)
    }
}
