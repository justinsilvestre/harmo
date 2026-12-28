//! The hypotheses from which readings are offered for a moment.

use crate::engine::decision::{Decided, Kept};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::chord_span;
use crate::offers::offer::common_chord::{PIVOT_WINDOW, TurnsBy};
use crate::theory::key::Key;
use crate::theory::label::Label;
use chord_bass::Basses;
use futures::Turns;
pub use futures::{ChordEnd, Futures};
use judge::{Judged, Reading, Span, judge};
use reasons::{LeftOut, Offered, telling};
pub use shared::SharedPools;
use std::sync::Arc;

pub mod chord_bass;
pub mod futures;
mod judge;
mod key_in_play;
pub mod member_bass;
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
    // At the end of the piece one of the whole piece serves every moment.
    let from = if heard.is_over() { 0 } else { heard.now() };
    let futures = heard.shared_pools().futures.get_or_build(heard, || Futures::of(heard, from, &held));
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
    let mut readings: Vec<Reading> = Vec::new();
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
            let ends = ends.iter().filter(|end| end.label == label);
            let span = |end: &ChordEnd| Span {
                start,
                latest_start,
                end: end.end.max(now),
                members: end.members,
                key_in_play: Some(end.key_in_play),
            };
            let spans = ends.map(span).collect();
            readings.push(Reading { hypothesis, label, spans, over_pedal: None, goes_on_from: None });
        }
    }
    readings
}

/// A reading that a hypothesis gives the moment and the pool does not offer from it, with why.
pub type PoolLeftOut = ((KeyHypothesisId, Label), LeftOut);

/// The hypotheses from which readings are offered for a moment, each with the reading it gives the moment and why it is
/// offered, in the order they were stored: no score orders them.
pub struct OfferPool {
    readings: Kept<(KeyHypothesisId, Label), Offered>,
    left_out: Vec<PoolLeftOut>,
    /// The futures of every history of the pool (`futures`), for the pool of the states at the moment.
    futures: Option<Arc<Futures>>,
    /// The keys that the futures turn to soon after the moment (`turns`), as found so far.
    turns: Turns,
    /// With futures: for each history of the pool, the members of its chord at the moment heard
    /// along each future on which it is offered.
    members: FastHashMap<(KeyHypothesisId, Label), Vec<u8>>,
    /// For diagnosis only (`HARMO_OFFER_CLASSES`): for each history of the pool and its reading, whether the chord
    /// began earlier in a history that left the same state than in its own (`.0`), and whether the notes bear it
    /// out only over that longer span, not over its own (`.1`).
    extended: FastHashMap<(KeyHypothesisId, Label), (bool, bool)>,
}

impl OfferPool {
    /// Returns the pool of the readings that a decision kept, with those it left out.
    fn of(
        heard: &Heard,
        Decided { kept, left_out }: Decided<Judged, Offered, LeftOut>,
        futures: Option<Arc<Futures>>,
    ) -> OfferPool {
        let mut members = FastHashMap::default();
        let mut extended = FastHashMap::default();
        for (judged, _) in kept.iter() {
            let id = (judged.reading.hypothesis, judged.reading.label);
            if diagnosing() {
                extended.insert(id, judged.extension(heard));
            }
            if futures.is_some() {
                members.insert(id, judged.spans_offered().map(|span| span.members).collect());
            }
        }
        let named = |judged: Judged| (judged.reading.hypothesis, judged.reading.label);
        let left_out = left_out.into_iter().map(|(judged, why)| (named(judged), why)).collect();
        OfferPool { readings: kept.map(named), left_out, futures, turns: Turns::default(), members, extended }
    }

    /// Returns the pool of the states held after the last slice heard, each with its own reading of the moment, less
    /// the readings the notes do not bear out, or `None` if no state is held there.
    pub fn heard(heard: &Heard) -> Option<Arc<OfferPool>> {
        OfferPool::shared(heard, false, None)
    }

    /// Returns the pool from which `config` offers the readings of the moment heard: the states held at the moment's
    /// slice that lead to a state held after the last slice heard, each with every way the music went on from it
    /// (`futures`), less the readings the notes do not bear out.
    pub fn for_offers(heard: &Heard, config: &OfferConfig) -> Option<Arc<OfferPool>> {
        let _unscored = crate::engine::unscored::forbid(true);
        OfferPool::shared(heard, true, config.pool_order)
    }

    /// Returns what `for_offers` returns, but does not keep it: the readers of the moment ask for another's.
    pub fn for_offers_once(heard: &Heard, config: &OfferConfig) -> Option<Arc<OfferPool>> {
        let _unscored = crate::engine::unscored::forbid(true);
        let (slices, now, last) = heard.identity();
        let kept = heard.shared_pools().pools.get(&(slices, now, last, true, config.pool_order));
        kept.unwrap_or_else(|| OfferPool::gathered(heard, true, config.pool_order).map(Arc::new))
    }

    /// Returns the pool gathered for the music heard, built once for the readers of a moment that ask for it together.
    fn shared(heard: &Heard, along_futures: bool, order: Option<u64>) -> Option<Arc<OfferPool>> {
        let (slices, now, last) = heard.identity();
        let key = (slices, now, last, along_futures, order);
        let gather = || OfferPool::gathered(heard, along_futures, order).map(Arc::new);
        heard.shared_pools().pools.get_or_build(key, gather)
    }

    fn gathered(heard: &Heard, along_futures: bool, order: Option<u64>) -> Option<OfferPool> {
        let (readings, futures) = match along_futures {
            true => {
                let (states, futures) = states_at_moment(heard)?;
                (readings_along(heard, &states, &futures), Some(futures))
            }
            false => (own_readings(heard, &states_held(heard)?), None),
        };
        let mut judged = judge(heard, readings);
        if let Some(seed) = order {
            permute(&mut judged, seed ^ heard.now() as u64);
        }
        let decided = Decided::each(judged, |Judged { outcomes, .. }| {
            telling(outcomes).expect("a reading has a span over which its chord is heard")
        });
        Some(OfferPool::of(heard, decided, futures))
    }

    /// Returns the hypotheses of the pool, in its order.
    pub fn hypotheses(&self) -> impl Iterator<Item = KeyHypothesisId> + '_ {
        self.read_hypotheses().map(|(hypothesis, _)| hypothesis)
    }

    /// Returns each reading of the pool, in its order, with its hypothesis and why it is offered from it.
    pub fn readings(&self) -> impl Iterator<Item = &((KeyHypothesisId, Label), Offered)> + '_ {
        self.readings.iter()
    }

    /// The readings that the pool does not offer, each with its hypothesis and why.
    pub fn left_out(&self) -> &[PoolLeftOut] {
        &self.left_out
    }

    /// Returns each hypothesis of the pool, in its order, with the reading it gives the moment.
    pub fn read_hypotheses(&self) -> impl Iterator<Item = (KeyHypothesisId, Label)> + '_ {
        self.readings.iter().map(|(reading, _)| *reading)
    }

    /// With futures, the members of the chord that a history of the pool gives the moment with
    /// a reading, heard by the report point along each of its futures that the notes bear out.
    pub fn members_heard(&self, hypothesis: KeyHypothesisId, label: Label) -> Option<&[u8]> {
        self.futures.as_ref()?;
        self.members.get(&(hypothesis, label)).map(Vec::as_slice)
    }

    /// For diagnosis: whether the chord of a history's reading began earlier in a history that left its state, and
    /// whether the notes bear it out only over that longer span (`extended`).
    pub fn extended(&self, hypothesis: KeyHypothesisId, label: Label) -> (bool, bool) {
        self.extended.get(&(hypothesis, label)).copied().unwrap_or_default()
    }

    /// Whether the notes bore out no reading of the moment, so that every reading in play was kept (diagnosis).
    pub fn none_borne_out(&self) -> bool {
        self.readings.iter().any(|(_, why)| matches!(why, Offered::NoneBorneOut))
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
