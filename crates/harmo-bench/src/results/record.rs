//! The summaries of a run that RESULTS.md is written from.

use super::closure::CollectionClosure;
use super::judged::JudgedEstimate;
use crate::offered::common_reading::CommonReading;
use crate::offered::order::OrderCounts;
use crate::offered::preferred::PreferredCounts;
use crate::report::SetRecord;
use crate::report::published::Comparison;

pub struct ResultsRecord {
    /// The bench's figures for each evaluated set.
    pub sets: Vec<SetRecord>,
    /// The judges' estimate of how much of the music is wrong, where it has been made.
    pub judged: Option<JudgedEstimate>,
    /// The order figures of the pieces of `tune`, judged at the end of the piece, from the lists they offer.
    pub order: Option<OrderCounts>,
    /// How the readings preferred compare with all those offered, over the same pieces.
    pub preferred: Option<PreferredCounts>,
    /// Where the label that two experts share is listed at the end of the piece, over the same pieces, by collection
    /// and together.
    pub common_reading: Vec<(&'static str, CommonReading)>,
    /// The comparison with AugmentedNet at the end of the piece, where the test pieces were evaluated.
    pub comparison: Option<Comparison>,
    /// The cadences, phrase endings and key changes offered at the end of the piece, by collection of `tune` and of
    /// the test pieces.
    pub closure: [Vec<CollectionClosure>; 2],
}
