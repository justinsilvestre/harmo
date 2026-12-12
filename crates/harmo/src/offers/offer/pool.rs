//! The hypotheses from which readings are offered for a moment.

use crate::engine::fast_hash::{FastHashMap, FastHashSet};
use crate::engine::layers::ranking::Ranking;
use crate::engine::merged::Merged;
use crate::engine::model::{Function, KeyHypothesisId};
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::MomentNotes;
use crate::theory::label::Label;
use every_past::{every_past, pasts_into};
use std::collections::BinaryHeap;

mod every_past;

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
    /// The standing of each merged hearing in `hypotheses`: the score of the hypothesis it was merged into,
    /// less how far below that one it stood where merged, at each merge since the moment; with the hypothesis
    /// it was merged into (the one that opened the new segment, where hearings are merged only there).
    merged: FastHashMap<KeyHypothesisId, (f32, KeyHypothesisId)>,
}

impl OfferPool {
    /// Returns the pool of a beam heard alone, or `None` if the beam is empty.
    pub fn of_beam(heard: &Heard, beam: Ranking<Function>) -> Option<OfferPool> {
        let best = heard.score(beam.first()?);
        Some(OfferPool { best, hypotheses: beam.iter().collect(), merged: FastHashMap::default() })
    }

    /// Returns the pool of the beam after the last slice heard, the hypotheses held beside it,
    /// and the hearings merged since the moment, or `None` if that beam is empty or not stored.
    pub fn heard(heard: &Heard) -> Option<OfferPool> {
        OfferPool::gathered(heard, false)
    }

    /// Returns the pool from which `config` offers the readings of the moment heard: where the listener states offer
    /// them, with every past recorded, whatever its standing, since how far a past stands below the best decides
    /// nothing there; otherwise the pool of `heard`.
    pub fn for_offers(heard: &Heard, config: &OfferConfig) -> Option<OfferPool> {
        OfferPool::gathered(heard, config.offers_by_states(heard))
    }

    fn gathered(heard: &Heard, keeps_every_past: bool) -> Option<OfferPool> {
        let mut pool = OfferPool::of_beam(heard, heard.latest_beam()?)?;
        let detail = heard.detail(heard.last()).unwrap_or(Ranking::EMPTY);
        pool.hypotheses.extend(detail.iter());
        match keeps_every_past && heard.merged().at_every_slice {
            true => pool.add_every_past(heard),
            false => pool.add_merged(heard, keeps_every_past),
        }
        if heard.merged().at_every_slice {
            pool.leave_out_pasts_sharpened(heard);
        }
        let score = |hypothesis: &KeyHypothesisId| pool.score(heard, *hypothesis);
        let mut scored: Vec<(KeyHypothesisId, f32)> =
            pool.hypotheses.iter().map(|&h| (h, score(&h))).collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        pool.hypotheses = scored.into_iter().map(|(h, _)| h).collect();
        Some(pool)
    }

    /// Returns the pool as `heard` does, but keeping the pasts that the notes do not bear out: for diagnosis.
    pub fn heard_with_every_past(heard: &Heard) -> Option<OfferPool> {
        let mut pool = OfferPool::of_beam(heard, heard.latest_beam()?)?;
        let detail = heard.detail(heard.last()).unwrap_or(Ranking::EMPTY);
        pool.hypotheses.extend(detail.iter());
        pool.add_merged(heard, false);
        Some(pool)
    }

    /// The score of a hypothesis in the pool: its own, or for a merged hearing, its standing.
    pub fn score(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> f32 {
        self.merged.get(&hypothesis).map_or_else(|| heard.score(hypothesis), |&(standing, _)| standing)
    }

    /// For a merged hearing of the pool, the hypothesis it was merged into.
    pub fn merged_at(&self, hypothesis: KeyHypothesisId) -> Option<KeyHypothesisId> {
        self.merged.get(&hypothesis).map(|&(_, opening)| opening)
    }

    /// Reports whether a hypothesis of the pool is a merged hearing.
    pub fn is_merged(&self, hypothesis: KeyHypothesisId) -> bool {
        self.merged.contains_key(&hypothesis)
    }

    /// Returns each hypothesis whose score falls no more than `margin` below the beam's best, best first.
    pub fn within<'a>(&'a self, heard: &'a Heard, margin: f32) -> impl Iterator<Item = KeyHypothesisId> + 'a {
        let is_close =
            move |hypothesis: &KeyHypothesisId| self.best - self.score(heard, *hypothesis) <= margin;
        self.hypotheses.iter().copied().filter(is_close)
    }

    /// Leaves out the pasts whose reading of the moment the notes heard do not bear out (`bear_out_past`): in the
    /// search that holds a listener state, a past faces the conditions any reading held there faces, not a margin
    /// of score. A past whose chord, over the same bass, the reading ranked first names is borne out as that
    /// reading is, and differs from it only in its key.
    fn leave_out_pasts_sharpened(&mut self, heard: &Heard) {
        let notes = MomentNotes::of(heard);
        let reading = |h: KeyHypothesisId| heard.reading_at(h, heard.now());
        let first = (self.hypotheses.iter().copied())
            .find(|h| !self.merged.contains_key(h))
            .and_then(reading)
            .map(|label| (label.chord(), label.bass()));
        let is_borne_out =
            |label: Label| first == Some((label.chord(), label.bass())) || notes.bear_out_past(heard, &label);
        let mut judged: FastHashMap<Label, bool> = FastHashMap::default();
        let mut is_kept = |h: KeyHypothesisId| {
            reading(h).is_some_and(|label| *judged.entry(label).or_insert_with(|| is_borne_out(label)))
        };
        let left_out: FastHashSet<KeyHypothesisId> =
            self.merged.keys().copied().filter(|&h| !is_kept(h)).collect();
        self.hypotheses.retain(|h| !left_out.contains(h));
        self.merged.retain(|h, _| !left_out.contains(h));
    }

    /// Adds every past of the moment that the search holding a listener state kept (`every_past`).
    fn add_every_past(&mut self, heard: &Heard) {
        let held: Vec<(KeyHypothesisId, f32)> =
            self.hypotheses.iter().map(|&h| (h, heard.score(h))).collect();
        self.merged = every_past(heard, &held);
        self.hypotheses.extend(self.merged.keys().copied());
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
    fn eq(&self, other: &Standing) -> bool {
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
    fn cmp(&self, other: &Standing) -> std::cmp::Ordering {
        self.score.total_cmp(&other.score)
    }
}
