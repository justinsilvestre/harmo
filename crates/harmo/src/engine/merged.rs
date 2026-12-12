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

use super::fast_hash::FastHashMap;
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
    /// For each stored key hypothesis, the hypothesis that opened its last segment; not recorded where hearings are
    /// merged at every slice, since the readings offered then read the pasts of every hypothesis on a path.
    pub opened_at: Vec<u32>,
    /// Whether hearings are merged at every slice, as in the search that holds a listener state, rather than only
    /// where a segment opens.
    pub at_every_slice: bool,
}

impl MergedHearings {
    pub const fn new() -> MergedHearings {
        MergedHearings {
            margin: 0.0,
            by_opening: BTreeMap::new(),
            opened_at: Vec::new(),
            at_every_slice: false,
        }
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
            at_every_slice: self.at_every_slice,
        }
    }

    /// Returns the hearings merged into the segment that `opening` opened.
    pub fn into(&self, opening: KeyHypothesisId) -> &[Merged] {
        self.by_opening.get(&opening.0).map_or(&[], Vec::as_slice)
    }

    /// Returns how many stored hypotheses have hearings recorded, how many hearings are recorded in all, and
    /// about how many bytes the record takes up.
    pub fn size(&self) -> (usize, usize, usize) {
        let entries = self.by_opening.len();
        let hearings: usize = self.by_opening.values().map(Vec::len).sum();
        let capacity: usize = self.by_opening.values().map(Vec::capacity).sum();
        let per_entry = size_of::<u32>() + size_of::<Vec<Merged>>() + 16;
        let bytes =
            entries * per_entry + capacity * size_of::<Merged>() + self.opened_at.len() * size_of::<u32>();
        (entries, hearings, bytes)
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
            if !self.at_every_slice {
                self.record_opening(id, hypothesis.parent, opens);
            }
            if opens && hypothesis.parent != KeyHypothesisId::NONE {
                let segment_chord = &chord.get(hypothesis.reads).unit.chord;
                let merge = merge_key(hypothesis.parent, beside, &hypothesis.unit, segment_chord);
                let Some(merged) = pending.get(&merge) else { continue };
                if !self.at_every_slice {
                    self.by_opening.insert(id.0, merged.clone());
                    continue;
                }
                let within = within_margin(merged.iter().copied(), margin);
                if !within.is_empty() {
                    self.by_opening.insert(id.0, within);
                }
            }
        }
    }

    /// Records the hypothesis that opened the last segment of `id`, which grew from `parent`.
    fn record_opening(&mut self, id: KeyHypothesisId, parent: KeyHypothesisId, opens: bool) {
        let opening = match opens {
            true => id.0,
            false => self.opened_at.get(parent.0 as usize).copied().unwrap_or(u32::MAX),
        };
        if self.opened_at.len() <= id.0 as usize {
            self.opened_at.resize(id.0 as usize + 1, u32::MAX);
        }
        self.opened_at[id.0 as usize] = opening;
    }

    /// Records the pasts merged into each hypothesis just stored because they left the same listener state
    /// (see `search::listener`), beside any merged where its segment opened. Unlike those, they are recorded for
    /// hypotheses that extend a segment as well. A history recorded twice is kept once, at its best standing.
    /// Like those, a past is recorded only within the margin: one that fell further below the hypothesis it was
    /// merged into can never be offered, since its standing stays that far below the best.
    pub fn record_pasts(&mut self, stored: &[KeyHypothesisId], pasts: Vec<Vec<Merged>>) {
        for (id, pasts) in stored.iter().zip(pasts).filter(|(_, pasts)| !pasts.is_empty()) {
            let before = self.by_opening.remove(&id.0).unwrap_or_default();
            let record = within_margin(before.into_iter().chain(pasts), self.margin);
            if !record.is_empty() {
                self.by_opening.insert(id.0, record);
            }
        }
    }
}

/// How far beyond the margin a hearing is still recorded, so that rounding in the standing the readings offered
/// compute from it never leaves out one they would have counted.
const ROUNDING: f32 = 1e-3;

/// Returns the hearings whose deficit is within `margin`, each history once at its best standing, best first; of
/// equal deficits, the first given comes first.
fn within_margin(hearings: impl Iterator<Item = Merged>, margin: f32) -> Vec<Merged> {
    let mut kept: Vec<Merged> = Vec::new();
    let mut index: FastHashMap<KeyHypothesisId, usize> = FastHashMap::default();
    for hearing in hearings.filter(|hearing| hearing.deficit <= margin + ROUNDING) {
        match index.get(&hearing.hypothesis) {
            Some(&at) => kept[at].deficit = kept[at].deficit.min(hearing.deficit),
            None => {
                index.insert(hearing.hypothesis, kept.len());
                kept.push(hearing);
            }
        }
    }
    kept.sort_by(|a, b| a.deficit.total_cmp(&b.deficit));
    kept.shrink_to_fit();
    kept
}
