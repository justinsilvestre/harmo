//! The slices of the analysis document: when each slice index used elsewhere in the document sounds.

use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::score::model::Score;
use crate::score::slicing::Slice;
use serde::Serialize;

/// When a slice sounds, in quarter notes from the start of the piece, and the measure it begins in.
#[derive(Serialize)]
pub struct SliceOutput {
    pub start: f64,
    pub end: f64,
    pub measure: String,
    /// The last slice that must have been heard before what is read from the states held after this slice can be given
    /// (`Heard::given_through`).
    pub given_slice: usize,
}

/// Describes every slice, in order, so that a slice index is a position in the list.
pub fn slices_output(score: &Score, slices: &[Slice], analysis: &Analysis) -> Vec<SliceOutput> {
    let slice_output = |heard: Heard| {
        let slice = &slices[heard.now()];
        SliceOutput {
            start: slice.start,
            end: slice.end(),
            measure: score.measures[slice.measure].number.clone(),
            given_slice: heard.given_through(),
        }
    };
    Heard::moments(analysis, slices, 0.0).map(slice_output).collect()
}
