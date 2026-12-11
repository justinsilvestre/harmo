//! How much of two analysts' disagreement bass practice, level of detail, the cadential six-four, the two spellings of a dominant, tonicization and pivot placement explain:
//! the frames where the analysts differ under the other equivalences,
//! and agree once one of these is allowed.

use super::equivalence::{EXPLAINED_EQUIVALENCES, Equivalences};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Frame counts over every pair of analysts.
#[derive(Clone, Debug, Default, Serialize)]
pub struct PracticeExplained {
    pub frames: u64,
    /// Frames where the analysts disagree with these equivalences left out.
    pub disagreements: u64,
    /// Of those, the frames where the analysts agree once each of these equivalences is added,
    /// in the order of `EXPLAINED_EQUIVALENCES`, each frame counted for the first that explains it.
    pub explained: [u64; EXPLAINED_EQUIVALENCES.len()],
}

impl PracticeExplained {
    /// Adds a frame, given whether the analysts agree there under a set of equivalences,
    /// and the equivalences applied.
    pub fn add_frame(&mut self, agree: impl Fn(Equivalences) -> bool, applied: Equivalences) {
        self.frames += 1;
        let mut equivalences = EXPLAINED_EQUIVALENCES.iter().fold(applied, |set, &e| set.without(e));
        if agree(equivalences) {
            return;
        }
        self.disagreements += 1;
        for (index, &practice) in EXPLAINED_EQUIVALENCES.iter().enumerate() {
            if !applied.contains(practice) {
                continue;
            }
            equivalences = equivalences.with(practice);
            if agree(equivalences) {
                self.explained[index] += 1;
                return;
            }
        }
    }

    pub fn merge(&mut self, other: &PracticeExplained) {
        self.frames += other.frames;
        self.disagreements += other.disagreements;
        for (mine, theirs) in self.explained.iter_mut().zip(other.explained) {
            *mine += theirs;
        }
    }

    pub fn summary(&self) -> PracticeSummary {
        let named = EXPLAINED_EQUIVALENCES.iter().zip(self.explained);
        PracticeSummary {
            frames: self.frames,
            disagreements: self.disagreements,
            explained: named.map(|(e, frames)| (e.name().to_string(), frames)).collect(),
        }
    }
}

/// The counts of `PracticeExplained`, with each equivalence named.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PracticeSummary {
    pub frames: u64,
    pub disagreements: u64,
    pub explained: BTreeMap<String, u64>,
}

impl PracticeSummary {
    /// Returns the share of the disagreements that the named equivalence explains.
    pub fn share(&self, name: &str) -> f64 {
        let explained = self.explained.get(name).copied().unwrap_or(0);
        if self.disagreements == 0 { 0.0 } else { explained as f64 / self.disagreements as f64 }
    }
}
