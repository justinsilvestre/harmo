//! The summaries of a run that RESULTS.md is written from.

use super::judged::JudgedEstimate;
use crate::report::SetRecord;

pub struct ResultsRecord {
    /// The bench's figures for each evaluated set.
    pub sets: Vec<SetRecord>,
    /// The judges' estimate of how much of the music is wrong, where it has been made.
    pub judged: Option<JudgedEstimate>,
}
