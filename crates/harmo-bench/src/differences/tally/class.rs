//! Counts for one class of disagreement frames, merged per benchmark set.

use crate::differences::beam::absence::Absence;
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
    pub missing_below_cutoff: u64,
    /// Readings not held in the beam, by how the search lost them.
    pub missing_cut_by_width: u64,
    pub missing_cut_by_chord_hypotheses: u64,
    pub missing_cut_at_proposal: u64,
    pub missing_never_held: u64,
    /// Sum of how many quarter notes after the frame's slice began the readings cut by width
    /// or by the chord hypothesis limit were pruned.
    pub pruned_after: f64,
    /// Sum of the score gaps between the best hypothesis and the best one holding a reading
    /// that was in the beam but below the cut-off.
    pub below_cutoff_gap: f64,
    /// Sum of the ranks of those readings among the distinct readings of the layer in the beam
    /// (1 = the best hypothesis's reading).
    pub below_cutoff_rank: u64,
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
        self.missing_below_cutoff += other.missing_below_cutoff;
        self.missing_cut_by_width += other.missing_cut_by_width;
        self.missing_cut_by_chord_hypotheses += other.missing_cut_by_chord_hypotheses;
        self.missing_cut_at_proposal += other.missing_cut_at_proposal;
        self.missing_never_held += other.missing_never_held;
        self.pruned_after += other.pruned_after;
        self.below_cutoff_gap += other.below_cutoff_gap;
        self.below_cutoff_rank += other.below_cutoff_rank;
        keep_longest(&mut self.examples, &other.examples);
    }

    pub fn add_absence(&mut self, absence: Absence) {
        match absence {
            Absence::Width { after } => {
                self.missing_cut_by_width += 1;
                self.pruned_after += after;
            }
            Absence::ChordHypotheses { after } => {
                self.missing_cut_by_chord_hypotheses += 1;
                self.pruned_after += after;
            }
            Absence::CutAtProposal => self.missing_cut_at_proposal += 1,
            Absence::NeverHeld => self.missing_never_held += 1,
        }
    }

    /// The mean of `pruned_after` over the readings it sums.
    pub fn mean_pruned_after(&self) -> f64 {
        self.pruned_after / (self.missing_cut_by_width + self.missing_cut_by_chord_hypotheses).max(1) as f64
    }
}
