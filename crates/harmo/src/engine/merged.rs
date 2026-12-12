//! Hearings merged where a new chord begins.
//!
//! A new chord opens only after the hypothesis that leads into it best (see `parents`). Another hypothesis that
//! hears the music before the chord otherwise, and leads into it a little less well, is merged into that one:
//! from the new chord on, the search follows only the best hearing of the past. Under the search's own
//! assumption that what follows scores alike after either past, the merged hearing would have gone on scoring
//! exactly as the best one does, less the gap between their lead-ins. So the search records, for each new
//! segment, the hearings merged into it with that gap, and the readings offered later can count each one as
//! still held at its standing (Temperley 2001, pp. 15–19: the best analysis ending in each state is kept, and
//! every other analysis of the past differs from it by what it scored before that state).

use super::layers::Store;
use super::model::{ChordHypothesisId, ChordSegment, Function, KeyHypothesisId};
use crate::theory::chord::Chord;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};

/// A hearing of the music before a new segment that was merged into the hypothesis that opened it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Merged {
    /// The hypothesis left, whose last slice is the one before the new segment.
    pub hypothesis: KeyHypothesisId,
    /// How much less well it led into the new segment than the hypothesis it opened after.
    pub deficit: f32,
}

/// The hearings merged at each new segment kept by the search.
#[derive(Clone, Debug, Default)]
pub struct MergedHearings {
    /// The largest deficit recorded; zero when none are recorded.
    pub margin: f32,
    /// For each stored hypothesis that opens a segment, the hearings merged into it there, best first; and, in the
    /// search that holds a listener state, for any stored hypothesis, the pasts merged into it.
    pub by_opening: BTreeMap<u32, Vec<Merged>>,
    /// For each stored key hypothesis, the hypothesis that opened its last segment.
    pub opened_at: Vec<u32>,
}

impl MergedHearings {
    pub const fn new() -> MergedHearings {
        MergedHearings { margin: 0.0, by_opening: BTreeMap::new(), opened_at: Vec::new() }
    }

    /// Returns the hearings recorded for the first `count` key hypotheses stored, and for no later one.
    pub fn of_first(&self, count: usize) -> MergedHearings {
        MergedHearings {
            margin: self.margin,
            by_opening: self
                .by_opening
                .range(..count as u32)
                .map(|(&id, merged)| (id, merged.clone()))
                .collect(),
            opened_at: self.opened_at.iter().take(count).copied().collect(),
        }
    }

    /// Returns the hearings merged into the segment that `opening` opened.
    pub fn into(&self, opening: KeyHypothesisId) -> &[Merged] {
        self.by_opening.get(&opening.0).map_or(&[], Vec::as_slice)
    }

    /// Returns the hypothesis that opened the last segment of `hypothesis`, if recorded.
    pub fn opening_of(&self, hypothesis: KeyHypothesisId) -> Option<KeyHypothesisId> {
        self.opened_at.get(hypothesis.0 as usize).map(|&id| KeyHypothesisId::new(id))
    }
}

/// What identifies a new segment before it is stored: the hypothesis it opens after, whether it is held
/// beside the beam, and its reading.
pub type MergeKey = (u32, bool, u64);

/// Returns the key of a new segment opened after `parent` with the given reading.
pub fn merge_key(parent: KeyHypothesisId, beside: bool, function: &Function, chord: &Chord) -> MergeKey {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    function.hash(&mut hasher);
    chord.hash(&mut hasher);
    (parent.0, beside, hasher.finish())
}

/// The hearings merged at the new segments proposed on one slice, by key.
pub type PendingMerged = HashMap<MergeKey, Vec<Merged>>;

impl MergedHearings {
    /// Records the hearings merged into the hypotheses just stored, `beam` and then `detail`, that open
    /// a segment, from those proposed at their slice, and the segment's opening for every one of them.
    pub fn record(
        &mut self,
        (key, chord): (&Store<Function, ChordHypothesisId>, &Store<ChordSegment, u32>),
        pending: &PendingMerged,
        (beam, detail): (&[KeyHypothesisId], &[KeyHypothesisId]),
        margin: f32,
    ) {
        self.margin = margin;
        let stored = beam.iter().map(|&id| (id, false)).chain(detail.iter().map(|&id| (id, true)));
        for (id, beside) in stored {
            let hypothesis = key.get(id);
            let opens = hypothesis.parent == hypothesis.previous;
            let opening = if opens {
                id.0
            } else {
                self.opened_at.get(hypothesis.parent.0 as usize).copied().unwrap_or(u32::MAX)
            };
            if self.opened_at.len() <= id.0 as usize {
                self.opened_at.resize(id.0 as usize + 1, u32::MAX);
            }
            self.opened_at[id.0 as usize] = opening;
            if opens && hypothesis.parent != KeyHypothesisId::NONE {
                let segment_chord = &chord.get(hypothesis.reads).unit.chord;
                let merge = merge_key(hypothesis.parent, beside, &hypothesis.unit, segment_chord);
                if let Some(merged) = pending.get(&merge) {
                    self.by_opening.insert(id.0, merged.clone());
                }
            }
        }
    }

    /// Records the pasts merged into each hypothesis just stored because they left the same listener state
    /// (see `search::listener`), beside any merged where its segment opened. Unlike those, they are recorded for
    /// hypotheses that extend a segment as well. A history recorded twice is kept once, at its best standing.
    pub fn record_pasts(&mut self, stored: &[KeyHypothesisId], pasts: Vec<Vec<Merged>>) {
        for (id, pasts) in stored.iter().zip(pasts).filter(|(_, pasts)| !pasts.is_empty()) {
            let record = self.by_opening.entry(id.0).or_default();
            for past in pasts {
                match record.iter_mut().find(|kept| kept.hypothesis == past.hypothesis) {
                    Some(kept) => kept.deficit = kept.deficit.min(past.deficit),
                    None => record.push(past),
                }
            }
            record.sort_by(|a, b| a.deficit.total_cmp(&b.deficit));
        }
    }
}
