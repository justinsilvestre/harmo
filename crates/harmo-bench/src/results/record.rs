//! The summaries of a run that RESULTS.md is written from.

use super::judged::JudgedEstimate;
use crate::offered::order::OrderCounts;
use crate::report::SetRecord;
use crate::report::published::Comparison;

pub struct ResultsRecord {
    /// The bench's figures for each evaluated set.
    pub sets: Vec<SetRecord>,
    /// The judges' estimate of how much of the music is wrong, where it has been made.
    pub judged: Option<JudgedEstimate>,
    /// The order figures of the pieces of `tune`, judged at the end of the piece, from the lists they offer.
    pub order: Option<OrderCounts>,
    /// The comparison with AugmentedNet at the end of the piece, where the test pieces were evaluated.
    pub comparison: Option<Comparison>,
}
