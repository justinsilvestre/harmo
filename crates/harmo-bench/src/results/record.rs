//! The summaries of a run that RESULTS.md is written from.

use super::judged::JudgedEstimate;
use crate::report::SetRecord;
use crate::report::published::Comparison;

pub struct ResultsRecord {
    /// The bench's figures for each evaluated set.
    pub sets: Vec<SetRecord>,
    /// The judges' estimate of how much of the music is wrong, where it has been made.
    pub judged: Option<JudgedEstimate>,
    /// The comparison with AugmentedNet at the end of the piece, where the test pieces were evaluated.
    pub comparison: Option<Comparison>,
}
