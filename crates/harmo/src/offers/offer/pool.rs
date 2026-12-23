//! The hypotheses from which readings are offered for a moment.

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::{MomentNotes, chord_span};
use crate::offers::offer::common_chord::named_in;
use crate::rules::chord::condition::stray::{Stray, stray_note};
use crate::theory::chord::Chord;
use crate::theory::diatonic::is_diatonic;
use crate::theory::label::Label;
pub use futures::{ChordEnd, Futures};
pub use shared::SharedPools;
use std::sync::Arc;

pub mod futures;
mod key_in_play;
pub mod member_bass;
mod shared;

/// Whether diagnosis is on: `HARMO_OFFER_CLASSES` is set.
fn diagnosing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("HARMO_OFFER_CLASSES").is_some())
}

/// A reading a history of the pool gives the moment, with the spans of its chord there, from where it began to
/// where it ended, each with the members heard in it and, where the pool has futures, whether its key is in
/// play on a future along which it ends there.
struct Reading {
    hypothesis: KeyHypothesisId,
    label: Label,
    spans: Vec<Span>,
}

struct Span {
    start: usize,
    /// The latest slice at which a history that came to the state began the chord (`Futures::latest_start`).
    latest_start: usize,
    end: usize,
    members: u8,
    key_in_play: Option<bool>,
}

/// Returns, for each span of each reading, the note sounding at the moment that keeps its chord from being offered there,
/// if any (`stray_note`).
fn strays(heard: &Heard, entries: &[Reading]) -> Vec<Vec<Option<Stray>>> {
    let slices = &heard.slices()[..=heard.last()];
    let mut found: FastHashMap<(usize, usize, Chord), Option<Stray>> = FastHashMap::default();
    let mut stray = |label: Label, span: &Span| {
        let (chord, start, end) = (label.chord(), span.latest_start, span.end);
        *found
            .entry((start, end, chord))
            .or_insert_with(|| stray_note(slices, chord, (start, end), heard.now()))
    };
    entries.iter().map(|entry| entry.spans.iter().map(|span| stray(entry.label, span)).collect()).collect()
}

/// Returns the readings in which the histories whose own chord a note keeps from the moment (`stray_note`) hear the chord
/// that the notes state there, each with its hypothesis. `borne` says which spans of each reading the notes bear out, and
/// `unstrayed` which of those no such note rules out. The key heard does not rest on that one note, so the history goes on
/// in its key, and what sounds is named in it: the chord of a reading that stands, diatonic in the key, that holds every
/// note sounding and whose root, third and any seventh sound.
fn named_in_keys_held(
    heard: &Heard,
    entries: &[Reading],
    (borne, unstrayed): (&[Vec<bool>], &[Vec<bool>]),
) -> Vec<(KeyHypothesisId, Label)> {
    let is_any = |spans: &[bool]| spans.contains(&true);
    let standing: Vec<Label> = entries
        .iter()
        .zip(unstrayed)
        .filter(|(_, spans)| is_any(spans))
        .map(|(entry, _)| entry.label)
        .collect();
    let sounding = &heard.slices()[heard.now()].notes;
    let is_stated = |label: &Label| {
        let chord = label.chord();
        let members: Vec<Option<usize>> =
            sounding.iter().map(|note| chord.member_index_enharmonic(note.tpc)).collect();
        let identifying = (0..chord.members().count()).filter(|&member| member != 2);
        !members.contains(&None) && identifying.into_iter().all(|member| members.contains(&Some(member)))
    };
    let mut stated: Vec<Label> = Vec::new();
    for label in standing.iter().filter(|label| is_stated(label)) {
        if !stated.contains(label) {
            stated.push(*label);
        }
    }
    let mut named: Vec<(KeyHypothesisId, Label)> = Vec::new();
    for ((entry, borne), unstrayed) in entries.iter().zip(borne).zip(unstrayed) {
        if !is_any(borne) || is_any(unstrayed) {
            continue;
        }
        let key = entry.label.key;
        for label in stated.iter().filter(|label| is_diatonic(label.chord(), key)) {
            let reading = (entry.hypothesis, named_in(label, key));
            if !standing.contains(&reading.1) && !named.contains(&reading) {
                named.push(reading);
            }
        }
    }
    named
}

/// The hypotheses from which readings are offered for a moment, each with the reading it gives the moment, in the
/// order they were stored: no score orders them.
pub struct OfferPool {
    /// The hypotheses, in the order they were stored.
    pub hypotheses: Vec<KeyHypothesisId>,
    /// The reading that each of `hypotheses`, in the same order, gives the moment.
    pub readings: Vec<Option<Label>>,
    /// The futures of every history of the pool (`futures`), for the pool of the states at the moment.
    futures: Option<Futures>,
    /// With futures: for each history of the pool, the members of its chord at the moment heard
    /// along each future that the notes bear out (`leave_out_pasts_sharpened`).
    members: FastHashMap<(KeyHypothesisId, Label), Vec<u8>>,
    /// For diagnosis only: whether the notes bore out no reading of the moment, so that every reading in play was
    /// kept (`leave_out_pasts_sharpened`).
    none_borne_out: bool,
    /// For diagnosis only (`HARMO_OFFER_CLASSES`): for each history of the pool and its reading, whether the chord
    /// began earlier in a history that left the same state than in its own (`.0`), and whether the notes bear it
    /// out only over that longer span, not over its own (`.1`).
    extended: FastHashMap<(KeyHypothesisId, Label), (bool, bool)>,
}

impl OfferPool {
    fn of(hypotheses: Vec<KeyHypothesisId>, futures: Option<Futures>) -> OfferPool {
        OfferPool {
            hypotheses,
            readings: Vec::new(),
            futures,
            members: FastHashMap::default(),
            none_borne_out: false,
            extended: FastHashMap::default(),
        }
    }

    /// Reads the reading that each hypothesis of the pool gives the moment.
    fn read(&mut self, heard: &Heard) {
        self.readings = self.hypotheses.iter().map(|&h| heard.reading_at(h, heard.now())).collect();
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

    /// Returns the pool gathered for the music heard, built once for the readers of a moment that ask for it together.
    fn shared(heard: &Heard, along_futures: bool, order: Option<u64>) -> Option<Arc<OfferPool>> {
        let (slices, now, last) = heard.identity();
        let key = (slices, now, last, along_futures, order);
        heard.shared_pools().get_or_build(key, || OfferPool::gathered(heard, along_futures, order))
    }

    fn gathered(heard: &Heard, along_futures: bool, order: Option<u64>) -> Option<OfferPool> {
        let mut pool = match along_futures {
            true => OfferPool::states_at_moment(heard)?,
            false => OfferPool::states_held(heard)?,
        };
        pool.leave_out_pasts_sharpened(heard);
        if let Some(seed) = order {
            pool.permute(seed ^ heard.now() as u64);
        }
        Some(pool)
    }

    /// Returns the states held after the last slice heard, in the order they were stored, with their readings of the
    /// moment.
    fn states_held(heard: &Heard) -> Option<OfferPool> {
        let held: Vec<KeyHypothesisId> = heard.latest_beam()?.iter().collect();
        held.first()?;
        let mut pool = OfferPool::of(held, None);
        pool.read(heard);
        Some(pool)
    }

    /// Returns the states held at the moment's slice that lead to a state held after the last slice heard, in the
    /// order they were stored, with their futures.
    fn states_at_moment(heard: &Heard) -> Option<OfferPool> {
        let held: Vec<KeyHypothesisId> = heard.latest_beam()?.iter().collect();
        held.first()?;
        let (hypotheses, futures) = Futures::of(heard, &held);
        let mut pool = OfferPool::of(hypotheses, Some(futures));
        pool.read(heard);
        Some(pool)
    }

    /// Returns the pool from which the readings are offered, but keeping the pasts that the notes do not bear out:
    /// for diagnosis.
    pub fn with_every_past(heard: &Heard) -> Option<OfferPool> {
        OfferPool::states_at_moment(heard)
    }

    /// Puts the hypotheses and their readings in another order, the same for the same seed (`OfferConfig::pool_order`).
    fn permute(&mut self, seed: u64) {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for last in (1..self.hypotheses.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let other = (state % (last as u64 + 1)) as usize;
            self.hypotheses.swap(last, other);
            if self.readings.len() == self.hypotheses.len() {
                self.readings.swap(last, other);
            }
        }
    }

    /// Returns each hypothesis of the pool, in its order, with the reading it gives the moment.
    pub fn read_hypotheses(&self) -> impl Iterator<Item = (KeyHypothesisId, Option<Label>)> + '_ {
        self.hypotheses.iter().copied().zip(self.readings.iter().copied())
    }

    /// With futures, the last slice up to which the chord a hypothesis of the pool ends in goes
    /// on, on any of its futures (`Futures::chord_ends`), to the report point at most.
    pub fn chord_end(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Option<usize> {
        let ends = self.futures.as_ref()?.chord_ends(heard, hypothesis);
        ends.iter().map(|end| end.end.max(heard.now())).max()
    }

    /// Leaves out the readings of the moment that the notes heard do not bear out (`bear_out_over`).
    /// With futures, each state held at the moment's slice gives the readings it holds along its futures
    /// (`readings_along`), and one is borne out where the notes bear it out over any span of its chord, from where
    /// any history that left the state began it to where it ended on any future: the histories that leave one state
    /// are one, and which of them the search stored decides nothing (principle 5, decision 31). Elsewhere each
    /// history of the pool gives its own reading. Each faces the conditions any reading held faces.
    /// Where the notes bear out no reading of the moment, they tell none apart, and none is left out by them.
    /// Nor does a reading stand where a note sounding at the moment, struck under its chord and outside it, speaks for
    /// another chord (`stray_note`), unless that would leave no reading that the notes bear out. Its history goes on, and
    /// hears in its key the chord that the notes state there (`named_in_keys_held`).
    /// A reading whose key is not in play by the report point is a common chord named before a sign that has not come
    /// (`key_in_play`; decision 6), and is left out as well; with futures, the key must be in play
    /// on a future along which the chord is borne out, not on another.
    fn leave_out_pasts_sharpened(&mut self, heard: &Heard) {
        let notes = MomentNotes::of(heard);
        let entries = match self.futures.as_ref() {
            Some(futures) => self.readings_along(heard, futures),
            None => self.own_readings(heard),
        };
        let mut judged: FastHashMap<(usize, usize, Label), bool> = FastHashMap::default();
        let mut is_borne_out = |label: Label, (start, end): (usize, usize)| {
            *judged
                .entry((start, end, label))
                .or_insert_with(|| notes.bear_out_over(heard, &label, (start, end)))
        };
        let is_key_heard = |entry: &Reading, span: &Span| match span.key_in_play {
            Some(key_in_play) => key_in_play,
            None => key_in_play::is_heard(heard, entry.hypothesis, entry.label.key),
        };
        let in_play: Vec<Vec<bool>> = (entries.iter())
            .map(|entry| entry.spans.iter().map(|span| is_key_heard(entry, span)).collect())
            .collect();
        let borne: Vec<Vec<bool>> = (entries.iter().zip(&in_play))
            .map(|(entry, in_play)| {
                let spans = entry.spans.iter().zip(in_play);
                spans
                    .map(|(span, &in_play)| in_play && is_borne_out(entry.label, (span.start, span.end)))
                    .collect()
            })
            .collect();
        let strays = strays(heard, &entries);
        let without = |(borne, strays): (&Vec<bool>, &Vec<Option<Stray>>)| -> Vec<bool> {
            borne.iter().zip(strays).map(|(&borne, stray)| borne && stray.is_none()).collect()
        };
        let unstrayed: Vec<Vec<bool>> = borne.iter().zip(&strays).map(without).collect();
        let strays_tell = unstrayed.iter().flatten().any(|&stands| stands);
        let named = match strays_tell {
            true => named_in_keys_held(heard, &entries, (&borne, &unstrayed)),
            false => Vec::new(),
        };
        let borne = if strays_tell { unstrayed } else { borne };
        let any_borne_out = borne.iter().flatten().any(|&borne| borne);
        self.none_borne_out = !any_borne_out;
        if crate::engine::search::listener::trace::is_on() {
            for ((entry, in_play), strays) in entries.iter().zip(&in_play).zip(&strays) {
                let span = |(span, &in_play): (&Span, &bool)| {
                    (span.start, span.end, in_play, is_borne_out(entry.label, (span.start, span.end)))
                };
                let spans = entry.spans.iter().zip(in_play).map(span).collect();
                crate::engine::search::listener::trace::offer_entry(
                    heard.now(),
                    entry.label,
                    spans,
                    any_borne_out,
                    if strays_tell { strays.iter().flatten().next().copied() } else { None },
                );
            }
        }
        let mut kept: Vec<(KeyHypothesisId, Option<Label>)> = Vec::new();
        let mut members: FastHashMap<(KeyHypothesisId, Label), Vec<u8>> = FastHashMap::default();
        for ((entry, borne), in_play) in entries.iter().zip(borne).zip(in_play) {
            let passes = if any_borne_out { borne } else { in_play };
            let passes_all = passes.clone();
            let along: Vec<u8> = entry
                .spans
                .iter()
                .zip(passes)
                .filter(|(_, passes)| *passes)
                .map(|(span, _)| span.members)
                .collect();
            if along.is_empty() {
                continue;
            }
            if diagnosing() {
                let own = heard.segment_at(entry.hypothesis, heard.now()).map(|s| s.heard.start as usize);
                let longer = |start: usize| own.is_some_and(|own| start < own);
                let mut by_extension = |span: &Span| {
                    longer(span.start) && own.is_some_and(|own| !is_borne_out(entry.label, (own, span.end)))
                };
                let flags = (
                    entry.spans.iter().any(|span| longer(span.start)),
                    entry.spans.iter().zip(&passes_all).any(|(span, pass)| *pass && by_extension(span)),
                );
                self.extended.insert((entry.hypothesis, entry.label), flags);
            }
            kept.push((entry.hypothesis, Some(entry.label)));
            members.insert((entry.hypothesis, entry.label), along);
        }
        for (hypothesis, label) in named {
            kept.push((hypothesis, Some(label)));
            let sounding = heard.slices()[heard.now()].notes.iter();
            let heard_members = sounding.filter_map(|note| label.chord().member_index_enharmonic(note.tpc));
            members
                .insert((hypothesis, label), vec![heard_members.fold(0u8, |set, member| set | 1 << member)]);
        }
        (self.hypotheses, self.readings) = kept.into_iter().unzip();
        if self.futures.is_some() {
            self.members = members;
        }
    }

    /// Returns the reading each hypothesis of the pool gives the moment in its own history, with the span of its
    /// chord there and the members heard in it.
    fn own_readings(&self, heard: &Heard) -> Vec<Reading> {
        let now = heard.now();
        let own = |(hypothesis, reading): (KeyHypothesisId, Option<Label>)| {
            let (label, segment) = (reading?, heard.segment_at(hypothesis, now)?);
            let (start, end) = chord_span(heard, (hypothesis, None), &segment);
            let members = segment.heard.members_heard;
            let span = Span { start, latest_start: start, end, members, key_in_play: None };
            Some(Reading { hypothesis, label, spans: vec![span] })
        };
        self.read_hypotheses().filter_map(own).collect()
    }

    /// Returns the readings each state of the pool gives the moment along its futures (`futures`): its chord, from
    /// the earliest slice at which a history that came to the state began it, to where it ends on each future, named
    /// as it is named there.
    fn readings_along(&self, heard: &Heard, futures: &Futures) -> Vec<Reading> {
        let now = heard.now();
        let mut readings: Vec<Reading> = Vec::new();
        for (hypothesis, reading) in self.read_hypotheses() {
            let (Some(own), Some(segment)) = (reading, heard.segment_at(hypothesis, now)) else { continue };
            let ends = match heard.segment(hypothesis).heard.start == segment.heard.start {
                true => futures.chord_ends(heard, hypothesis),
                false => {
                    let end = chord_span(heard, (hypothesis, None), &segment).1;
                    let members = segment.heard.members_heard;
                    let key_in_play = futures.tonics_through(heard, hypothesis).holds(own.key.tonic);
                    vec![ChordEnd { end, members, label: own, key_in_play }]
                }
            };
            let start = futures.earliest_start(heard, hypothesis);
            let latest_start = futures.latest_start(heard, hypothesis);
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
                readings.push(Reading { hypothesis, label, spans });
            }
        }
        readings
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
        self.none_borne_out
    }

    /// The futures of the histories of the pool, if it has them.
    pub fn futures(&self) -> Option<&Futures> {
        self.futures.as_ref()
    }
}
