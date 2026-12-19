//! Counts for one class of disagreement frames, merged per benchmark set.

use crate::differences::tally::{Example, keep_longest};
use serde::Serialize;

/// Disagreement frames of one class, counted per pair of analysts as the benchmark counts them.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ClassTally {
    /// The layer on which the class is judged (see `OfferLayer`).
    pub layer: String,
    pub frames: u64,
    /// Frames where the reading ranked first at the end matches either analyst's whole reading.
    pub top_matches_either: u64,
    /// Frames where both analysts' readings of the class's layer are offered.
    pub both_offered: u64,
    /// Analyst readings of the class's layer missing from the offered readings, by reason.
    pub missing_unproducible: u64,
    /// Missing although a hypothesis held when the readings are offered holds them.
    pub missing_held: u64,
    pub missing_never_held: u64,
    pub examples: Vec<Example>,
}

impl ClassTally {
    pub fn merge(&mut self, other: &ClassTally) {
        if self.layer.is_empty() {
            self.layer.clone_from(&other.layer);
        }
        self.frames += other.frames;
        self.top_matches_either += other.top_matches_either;
        self.both_offered += other.both_offered;
        self.missing_unproducible += other.missing_unproducible;
        self.missing_held += other.missing_held;
        self.missing_never_held += other.missing_never_held;
        keep_longest(&mut self.examples, &other.examples);
    }
}
