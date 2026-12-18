//! The hypotheses from which readings are offered for a moment.

use crate::engine::fast_hash::{FastHashMap, FastHashSet};
use crate::engine::layers::ranking::Ranking;
use crate::engine::merged::Merged;
use crate::engine::model::{Function, KeyHypothesisId};
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::{MomentNotes, chord_span, states_no_chord};
use crate::theory::label::Label;
use every_past::pasts_into;
pub use futures::{ChordEnd, Futures};
pub use shared::SharedPools;
use std::collections::BinaryHeap;
use std::sync::Arc;

mod every_past;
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
/// where it ended, each with the members heard in it and, where the listener states offer, whether its key is in
/// play on a future along which it ends there.
struct Reading {
    hypothesis: KeyHypothesisId,
    label: Label,
    spans: Vec<Span>,
}

struct Span {
    start: usize,
    end: usize,
    members: u8,
    key_in_play: Option<bool>,
}

/// The hypotheses from which readings are offered: a beam, best first,
/// with the hypotheses held beside it at another level of detail merged in by score,
/// and the hearings of the moment merged where a new segment began since (or, in the search that holds a listener
/// state, at any slice since), each at its standing.
/// Gaps are measured from the beam's best hypothesis, so a reading held at another level of detail
/// that scores above it does not push the beam's alternatives out of the margin.
pub struct OfferPool {
    /// The score of the beam's best hypothesis.
    pub best: f32,
    /// The hypotheses, best first; ties keep the beam's first.
    pub hypotheses: Vec<KeyHypothesisId>,
    /// The reading that each of `hypotheses`, in the same order, gives the moment.
    pub readings: Vec<Option<Label>>,
    /// The standing of each merged hearing in `hypotheses`: the score of the hypothesis it was merged into,
    /// less how far below that one it stood where merged, at each merge since the moment; with the hypothesis
    /// it was merged into (the one that opened the new segment, where hearings are merged only there).
    merged: FastHashMap<KeyHypothesisId, (f32, KeyHypothesisId)>,
    /// Where the listener states offer: the futures of every history of the pool (`futures`).
    futures: Option<Futures>,
    /// Where the listener states offer: for each history of the pool, the members of its chord at the moment heard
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
    /// Returns the pool of a beam heard alone, or `None` if the beam is empty.
    pub fn of_beam(heard: &Heard, beam: Ranking<Function>) -> Option<OfferPool> {
        let mut pool = OfferPool::unread(heard, beam)?;
        pool.read(heard);
        Some(pool)
    }

    /// Returns the pool of a beam heard alone without its readings, or `None` if the beam is empty.
    fn unread(heard: &Heard, beam: Ranking<Function>) -> Option<OfferPool> {
        let best = heard.score(beam.first()?);
        let (hypotheses, readings) = (beam.iter().collect(), Vec::new());
        Some(OfferPool {
            best,
            hypotheses,
            readings,
            merged: FastHashMap::default(),
            futures: None,
            members: FastHashMap::default(),
            none_borne_out: false,
            extended: FastHashMap::default(),
        })
    }

    /// Reads the reading that each hypothesis of the pool gives the moment.
    fn read(&mut self, heard: &Heard) {
        self.readings = self.hypotheses.iter().map(|&h| heard.reading_at(h, heard.now())).collect();
    }

    /// Returns the pool of the beam after the last slice heard, the hypotheses held beside it,
    /// and the hearings merged since the moment, or `None` if that beam is empty or not stored.
    pub fn heard(heard: &Heard) -> Option<Arc<OfferPool>> {
        OfferPool::shared(heard, false, None)
    }

    /// Returns the pool from which `config` offers the readings of the moment heard: where the listener states offer
    /// them, with every past recorded, whatever its standing, since how far a past stands below the best decides
    /// nothing there; otherwise the pool of `heard`.
    pub fn for_offers(heard: &Heard, config: &OfferConfig) -> Option<Arc<OfferPool>> {
        let _unscored = crate::engine::unscored::forbid(config.offers_by_states(heard));
        OfferPool::shared(heard, config.offers_by_states(heard), config.pool_order)
    }

    /// Returns the pool gathered for the music heard, built once for the readers of a moment that ask for it together.
    fn shared(heard: &Heard, keeps_every_past: bool, order: Option<u64>) -> Option<Arc<OfferPool>> {
        let (slices, now, last) = heard.identity();
        let key = (slices, now, last, keeps_every_past, order);
        heard.shared_pools().get_or_build(key, || OfferPool::gathered(heard, keeps_every_past, order))
    }

    fn gathered(heard: &Heard, keeps_every_past: bool, order: Option<u64>) -> Option<OfferPool> {
        let by_states = keeps_every_past && heard.merged().at_every_slice;
        if by_states {
            let mut pool = OfferPool::of_states(heard)?;
            if let Some(seed) = order {
                pool.permute(seed ^ heard.now() as u64);
            }
            return Some(pool);
        }
        let mut pool = OfferPool::unread(heard, heard.latest_beam()?)?;
        let detail = heard.detail(heard.last()).unwrap_or(Ranking::EMPTY);
        pool.hypotheses.extend(detail.iter());
        pool.add_merged(heard, keeps_every_past);
        pool.read(heard);
        if heard.merged().at_every_slice {
            pool.leave_out_pasts_sharpened(heard);
        }
        let score = |hypothesis: &KeyHypothesisId| pool.score(heard, *hypothesis);
        let mut scored: Vec<(KeyHypothesisId, f32, Option<Label>)> =
            (pool.hypotheses.iter().zip(&pool.readings)).map(|(&h, &label)| (h, score(&h), label)).collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        (pool.hypotheses, pool.readings) = scored.into_iter().map(|(h, _, label)| (h, label)).unzip();
        Some(pool)
    }

    /// Returns the pool from which the listener states offer: the states held at the moment's slice that lead to a
    /// state held after the last slice heard, in the order they were stored, each with every way the music went on
    /// from it (`futures`), less the readings the notes do not bear out.
    fn of_states(heard: &Heard) -> Option<OfferPool> {
        let mut pool = OfferPool::states_at_moment(heard)?;
        pool.leave_out_pasts_sharpened(heard);
        Some(pool)
    }

    /// Returns the states held at the moment's slice that lead to a state held after the last slice heard, in the
    /// order they were stored, with their futures. It computes no score: its best and each standing are nothing.
    fn states_at_moment(heard: &Heard) -> Option<OfferPool> {
        let beam = heard.latest_beam()?;
        beam.first()?;
        let mut held: Vec<KeyHypothesisId> = beam.iter().collect();
        held.extend(heard.detail(heard.last()).unwrap_or(Ranking::EMPTY).iter());
        let (hypotheses, futures) = Futures::of(heard, &held);
        let mut pool = OfferPool {
            best: 0.0,
            hypotheses,
            readings: Vec::new(),
            merged: FastHashMap::default(),
            futures: Some(futures),
            members: FastHashMap::default(),
            none_borne_out: false,
            extended: FastHashMap::default(),
        };
        pool.read(heard);
        Some(pool)
    }

    /// Returns the pool from which `config` offers, but keeping the pasts that the notes do not bear out: for
    /// diagnosis.
    pub fn with_every_past(heard: &Heard, config: &OfferConfig) -> Option<OfferPool> {
        if config.offers_by_states(heard) {
            return OfferPool::states_at_moment(heard);
        }
        let mut pool = OfferPool::unread(heard, heard.latest_beam()?)?;
        let detail = heard.detail(heard.last()).unwrap_or(Ranking::EMPTY);
        pool.hypotheses.extend(detail.iter());
        pool.add_merged(heard, false);
        pool.read(heard);
        Some(pool)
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

    /// Returns each hypothesis of the pool, best first, with the reading it gives the moment.
    pub fn read_hypotheses(&self) -> impl Iterator<Item = (KeyHypothesisId, Option<Label>)> + '_ {
        self.hypotheses.iter().copied().zip(self.readings.iter().copied())
    }

    /// The score of a hypothesis in the pool: its own, or for a merged hearing, its standing.
    #[track_caller]
    pub fn score(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> f32 {
        crate::engine::unscored::touched("offer pool score");
        self.merged.get(&hypothesis).map_or_else(|| heard.score(hypothesis), |&(standing, _)| standing)
    }

    /// For a merged hearing of the pool, the hypothesis it was merged into.
    pub fn merged_at(&self, hypothesis: KeyHypothesisId) -> Option<KeyHypothesisId> {
        self.merged.get(&hypothesis).map(|&(_, opening)| opening)
    }

    /// Where the listener states offer, the last slice up to which the chord a hypothesis of the pool ends in goes
    /// on, on any of its futures (`Futures::chord_ends`), to the report point at most.
    pub fn chord_end(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Option<usize> {
        let ends = self.futures.as_ref()?.chord_ends(heard, hypothesis);
        ends.iter().map(|end| end.end.max(heard.now())).max()
    }

    /// Reports whether a hypothesis of the pool is a merged hearing.
    pub fn is_merged(&self, hypothesis: KeyHypothesisId) -> bool {
        self.merged.contains_key(&hypothesis)
    }

    /// Returns each hypothesis whose score falls no more than `margin` below the beam's best, best first.
    #[track_caller]
    pub fn within<'a>(&'a self, heard: &'a Heard, margin: f32) -> impl Iterator<Item = KeyHypothesisId> + 'a {
        crate::engine::unscored::touched("offer pool margin");
        let is_close =
            move |hypothesis: &KeyHypothesisId| self.best - self.score(heard, *hypothesis) <= margin;
        self.hypotheses.iter().copied().filter(is_close)
    }

    /// Leaves out the readings of the moment that the notes heard do not bear out (`bear_out_over`). Where the
    /// listener states offer, each state held at the moment's slice gives the readings it holds along its futures
    /// (`readings_along`), and one is borne out where the notes bear it out over any span of its chord, from where
    /// any history that left the state began it to where it ended on any future: the histories that leave one state
    /// are one, and which of them the search stored decides nothing (principle 5, decision 31). Elsewhere each
    /// history of the pool gives its own reading. Each faces the conditions any reading held faces, not a margin of
    /// score. Where the notes bear out no reading of the moment, they tell none apart, and none is left out by them.
    /// A reading whose key is not in play by the report point is a common chord named before a sign that has not come
    /// (`key_in_play`; decision 6), and is left out as well; where the listener states offer, the key must be in play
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
        let is_key_heard = |entry: &Reading, span: &Span| {
            let key = entry.label.key;
            let point = self.merged.get(&entry.hypothesis).map(|&(_, point)| point);
            is_on(Alternative::PivotUnborne)
                || match span.key_in_play {
                    Some(key_in_play) => key_in_play,
                    None => key_in_play::is_heard(heard, (entry.hypothesis, point), key),
                }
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
        let any_borne_out = borne.iter().flatten().any(|&borne| borne);
        let by_root = !any_borne_out && is_on(Alternative::OfferByRoot) && !states_no_chord(heard);
        let rooted: Vec<Vec<bool>> = match by_root {
            true => (entries.iter().zip(&in_play))
                .map(|(entry, in_play)| {
                    let spans = entry.spans.iter().zip(in_play);
                    spans
                        .map(|(span, &in_play)| {
                            in_play && notes.bear_out_root_over(heard, &entry.label, (span.start, span.end))
                        })
                        .collect()
                })
                .collect(),
            false => Vec::new(),
        };
        let any_rooted = rooted.iter().flatten().any(|&rooted| rooted);
        if any_rooted && crate::engine::search::listener::fires::is_on() {
            let leaves_out = (rooted.iter().flatten()).zip(in_play.iter().flatten()).any(|(&r, &p)| p && !r);
            if leaves_out {
                let at = heard.slices()[heard.now()].start;
                crate::engine::search::listener::fires::print("offer_by_root", at, at, None);
            }
        }
        self.none_borne_out = !any_borne_out && !any_rooted;
        if crate::engine::search::listener::trace::is_on() {
            if by_root {
                crate::engine::search::listener::trace::offer_by_root(heard.now(), any_rooted);
            }
            for (entry, in_play) in entries.iter().zip(&in_play) {
                let span = |(span, &in_play): (&Span, &bool)| {
                    (span.start, span.end, in_play, is_borne_out(entry.label, (span.start, span.end)))
                };
                let spans = entry.spans.iter().zip(in_play).map(span).collect();
                crate::engine::search::listener::trace::offer_entry(
                    heard.now(),
                    entry.label,
                    spans,
                    any_borne_out,
                );
            }
        }
        let mut kept: Vec<(KeyHypothesisId, Option<Label>)> = Vec::new();
        let mut members: FastHashMap<(KeyHypothesisId, Label), Vec<u8>> = FastHashMap::default();
        for (i, ((entry, borne), in_play)) in entries.iter().zip(borne).zip(in_play).enumerate() {
            let passes = match (any_borne_out, any_rooted) {
                (true, _) => borne,
                (false, true) => rooted[i].clone(),
                (false, false) => in_play,
            };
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
        let remaining: FastHashSet<KeyHypothesisId> = kept.iter().map(|(h, _)| *h).collect();
        (self.hypotheses, self.readings) = kept.into_iter().unzip();
        self.merged.retain(|h, _| remaining.contains(h));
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
            let span = Span { start, end, members: segment.heard.members_heard, key_in_play: None };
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

    /// Where the listener states offer, the members of the chord that a history of the pool gives the moment with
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

    /// Where the listener states offer, the futures of the histories of the pool.
    pub fn futures(&self) -> Option<&Futures> {
        self.futures.as_ref()
    }

    /// Adds the hearings of the moment that were merged into a hypothesis on the path of one in the pool after the
    /// moment (where a segment began, or at any slice in the search that holds a listener state),
    /// and those merged into them in turn, each at its standing,
    /// while that stays within the margin at which the search recorded them, unless `keeps_every_past`.
    fn add_merged(&mut self, heard: &Heard, keeps_every_past: bool) {
        let merged = heard.merged();
        if merged.margin <= 0.0 {
            return;
        }
        let floor = if keeps_every_past { f32::NEG_INFINITY } else { self.best - merged.margin };
        let mut queue: BinaryHeap<Standing> = BinaryHeap::new();
        for &hypothesis in &self.hypotheses {
            let score = heard.score(hypothesis);
            if score >= floor {
                queue.push(Standing { score, hypothesis });
            }
        }
        let mut visited: FastHashSet<KeyHypothesisId> = FastHashSet::default();
        while let Some(Standing { score, hypothesis }) = queue.pop() {
            let points = if merged.at_every_slice {
                merge_points_by_slice(heard, hypothesis)
            } else {
                merge_points_by_opening(heard, hypothesis)
            };
            for point in points.into_iter().take_while(|&point| visited.insert(point)) {
                for hearing in hearings_into(heard, point) {
                    let standing = score - hearing.deficit;
                    let is_new = !self.merged.contains_key(&hearing.hypothesis);
                    if standing >= floor && is_new {
                        self.merged.insert(hearing.hypothesis, (standing, point));
                        self.hypotheses.push(hearing.hypothesis);
                        queue.push(Standing { score: standing, hypothesis: hearing.hypothesis });
                    }
                }
            }
        }
    }
}

/// Returns the hearings merged into a hypothesis of a path: where hearings are merged only as a segment opens,
/// as the search recorded them; in the search that holds a listener state, its pasts (`pasts_into`).
fn hearings_into(heard: &Heard, point: KeyHypothesisId) -> Vec<Merged> {
    match heard.merged().at_every_slice {
        true => pasts_into(heard, point).collect(),
        false => heard.merged().merged_into(point).to_vec(),
    }
}

/// Returns the hypotheses on the path to `last`, latest first, that opened a segment after the moment: where the
/// search records hearings merged only as a new segment opens.
fn merge_points_by_opening(heard: &Heard, last: KeyHypothesisId) -> Vec<KeyHypothesisId> {
    let merged = heard.merged();
    let mut points = Vec::new();
    let mut last = last;
    while let Some(opening) = merged.opening_of(last).filter(|&o| o != KeyHypothesisId::NONE) {
        if heard.segment(opening).heard.start as usize <= heard.now() {
            break;
        }
        points.push(opening);
        last = heard.parent_of(opening);
    }
    points
}

/// Returns the hypotheses on the path to `last`, latest first, stored after the moment's slice: where the search
/// records pasts merged at every slice, as the search that holds a listener state does.
fn merge_points_by_slice(heard: &Heard, last: KeyHypothesisId) -> Vec<KeyHypothesisId> {
    let after = heard.first_stored_after(heard.now());
    let mut points = Vec::new();
    let mut last = last;
    while last != KeyHypothesisId::NONE && last.0 >= after {
        points.push(last);
        last = heard.parent_of(last);
    }
    points
}

/// A hypothesis with its score, ordered by score.
struct Standing {
    score: f32,
    hypothesis: KeyHypothesisId,
}

impl PartialEq for Standing {
    #[track_caller]
    fn eq(&self, other: &Standing) -> bool {
        crate::engine::unscored::touched("standing compared");
        self.score.total_cmp(&other.score).is_eq()
    }
}

impl Eq for Standing {}

impl PartialOrd for Standing {
    fn partial_cmp(&self, other: &Standing) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Standing {
    #[track_caller]
    fn cmp(&self, other: &Standing) -> std::cmp::Ordering {
        crate::engine::unscored::touched("standing compared");
        self.score.total_cmp(&other.score)
    }
}
