//! The pasts merged in the search: for each stored hypothesis, the other histories that left the same listener state
//! (see `search::listener`), or that led into the segment it opens, kept beside it so that the readings offered
//! count each one as held (docs/design/listener-state.md, principle 5).

pub mod pasts;

use super::model::{Function, KeyHypothesisId};
use crate::theory::chord::Chord;
use pasts::PastsRecord;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// The hearings merged at each new segment kept by the search.
#[derive(Clone, Debug, Default)]
pub struct MergedHearings {
    /// Every past merged into each stored hypothesis.
    pub pasts: PastsRecord,
}

impl MergedHearings {
    pub const fn new() -> MergedHearings {
        MergedHearings { pasts: PastsRecord::new() }
    }

    /// Returns the hearings recorded for the first `count` key hypotheses stored, and for no later one.
    pub fn of_first(&self, count: usize) -> MergedHearings {
        MergedHearings { pasts: self.pasts.of_first(count as u32) }
    }

    /// Returns the pasts kept beside a stored hypothesis in the search: the stored
    /// hypotheses of the slice before, other than its parent, whose histories were merged into it.
    pub fn pasts_of(&self, hypothesis: KeyHypothesisId) -> pasts::Pasts<'_> {
        self.pasts.of(hypothesis)
    }

    /// Returns how many stored hypotheses have pasts recorded, how many pasts are recorded in all, and about how
    /// many bytes the record takes up.
    pub fn size(&self) -> (usize, usize, usize) {
        self.pasts.size()
    }
}

/// What identifies a new segment before it is stored: the hypothesis it opens after, and its reading.
pub type MergeKey = (u32, u64);

/// Returns the key of a new segment opened after `parent` with the given reading.
pub fn merge_key(parent: KeyHypothesisId, function: &Function, chord: &Chord) -> MergeKey {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    function.hash(&mut hasher);
    chord.hash(&mut hasher);
    (parent.0, hasher.finish())
}

/// The hearings merged at the new segments proposed on one slice, by key.
pub type PendingMerged = HashMap<MergeKey, Vec<KeyHypothesisId>>;

impl MergedHearings {
    /// Records the pasts of each hypothesis just stored (`Holding::pasts`).
    pub fn record_pasts(&mut self, stored: &[KeyHypothesisId], pasts: Vec<Vec<KeyHypothesisId>>) {
        let entries = stored.iter().zip(pasts).filter(|(_, pasts)| !pasts.is_empty());
        let entries: Vec<(u32, Vec<KeyHypothesisId>)> = entries.map(|(id, pasts)| (id.0, pasts)).collect();
        self.pasts.write_slice(&entries);
    }
}
