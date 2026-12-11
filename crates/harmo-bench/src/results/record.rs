//! The summaries of a run that RESULTS.md is written from.

use super::judged::JudgedEstimate;
use crate::closure::intervals::ClosureTable;
use crate::differences::summary::SetDifferences;
use crate::report::SetRecord;

pub struct ResultsRecord {
    /// The bench's figures for each evaluated set.
    pub sets: Vec<SetRecord>,
    /// The differences from the experts for each set compared.
    pub differences: Vec<SetDifferences>,
    /// Precision, recall and F1 of cadences and phrase endings by split and corpus, with intervals.
    pub closure: Vec<ClosureTable>,
    /// The judges' estimate of how much of the music is wrong, where it has been made.
    pub judged: Option<JudgedEstimate>,
}
