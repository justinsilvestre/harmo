//! The slices of the analysis document: when each slice index used elsewhere in the document sounds.

use crate::score::model::Score;
use crate::score::slicing::Slice;
use serde::Serialize;

/// When a slice sounds, in quarter notes from the start of the piece, and the measure it begins in.
#[derive(Serialize)]
pub struct SliceOutput {
    pub start: f64,
    pub end: f64,
    pub measure: String,
}

/// Describes every slice, in order, so that a slice index is a position in the list.
pub fn slices_output(score: &Score, slices: &[Slice]) -> Vec<SliceOutput> {
    let slice_output = |slice: &Slice| SliceOutput {
        start: slice.start,
        end: slice.start + slice.duration,
        measure: score.measures[slice.measure].number.clone(),
    };
    slices.iter().map(slice_output).collect()
}
