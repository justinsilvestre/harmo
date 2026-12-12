//! The hypotheses from which readings are offered for a moment.

use crate::engine::fast_hash::{FastHashMap, FastHashSet};
use crate::engine::layers::ranking::Ranking;
use crate::engine::model::{Function, KeyHypothesisId};
use crate::heard::Heard;
use std::collections::BinaryHeap;

/// The hypotheses from which readings are offered: a beam, best first,
/// with the hypotheses held beside it at another level of detail merged in by score,
/// and the hearings of the moment merged where a new segment began since, each at its standing.
/// Gaps are measured from the beam's best hypothesis, so a reading held at another level of detail
/// that scores above it does not push the beam's alternatives out of the margin.
pub struct OfferPool {
    /// The score of the beam's best hypothesis.
    pub best: f32,
    /// The hypotheses, best first; ties keep the beam's first.
    pub hypotheses: Vec<KeyHypothesisId>,
    /// The standing of each merged hearing in `hypotheses`: the score of the hypothesis it was merged into,
    /// less how much less well it led into the new segment, at each merge since the moment; with the
    /// hypothesis that opened the new segment it was merged into.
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
        let mut pool = OfferPool::of_beam(heard, heard.latest_beam()?)?;
        let detail = heard.detail(heard.last()).unwrap_or(Ranking::EMPTY);
        pool.hypotheses.extend(detail.iter());
        pool.add_merged(heard);
        let score = |hypothesis: &KeyHypothesisId| pool.score(heard, *hypothesis);
        let mut scored: Vec<(KeyHypothesisId, f32)> =
            pool.hypotheses.iter().map(|&h| (h, score(&h))).collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        pool.hypotheses = scored.into_iter().map(|(h, _)| h).collect();
        Some(pool)
    }

    /// The score of a hypothesis in the pool: its own, or for a merged hearing, its standing.
    pub fn score(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> f32 {
        self.merged.get(&hypothesis).map_or_else(|| heard.score(hypothesis), |&(standing, _)| standing)
    }

    /// For a merged hearing of the pool, the hypothesis that opened the new segment it was merged into.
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

    /// Adds the hearings of the moment that were merged where a segment of a hypothesis in the pool began
    /// after the moment, and those merged into them in turn, each at its standing, while that stays within
    /// the margin at which the search recorded them.
    fn add_merged(&mut self, heard: &Heard) {
        let merged = heard.merged();
        if merged.margin <= 0.0 {
            return;
        }
        let floor = self.best - merged.margin;
        let mut queue: BinaryHeap<Standing> = BinaryHeap::new();
        for &hypothesis in &self.hypotheses {
            let score = heard.score(hypothesis);
            if score >= floor {
                queue.push(Standing { score, hypothesis });
            }
        }
        let mut visited: FastHashSet<KeyHypothesisId> = FastHashSet::default();
        while let Some(Standing { score, hypothesis }) = queue.pop() {
            let mut last = hypothesis;
            while let Some(opening) = merged.opening_of(last).filter(|&o| o != KeyHypothesisId::NONE) {
                if heard.segment(opening).heard.start as usize <= heard.now() || !visited.insert(opening) {
                    break;
                }
                for hearing in merged.into(opening) {
                    let standing = score - hearing.deficit;
                    let is_new = !self.merged.contains_key(&hearing.hypothesis);
                    if standing >= floor && is_new {
                        self.merged.insert(hearing.hypothesis, (standing, opening));
                        self.hypotheses.push(hearing.hypothesis);
                        queue.push(Standing { score: standing, hypothesis: hearing.hypothesis });
                    }
                }
                last = heard.parent_of(opening);
            }
        }
    }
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
