//! The held starts of the analysis document: the places where the reading held after some slice
//! begins a chord and the reading ranked first at the end does not, with the readings offered there.
//!
//! The readings offered for the spans of the reading ranked first at the end are listed with those spans.
//! A listener at a moment may hold a chord that begins elsewhere, and what was offered for it
//! is read here, so that the listener's view needs nothing of the reading ranked first at the end.

use super::key::status::KeyStatusOutput;
use super::offers::OffersOutput;
use crate::engine::path::SegmentReading;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::score::slicing::Slice;
use serde::Serialize;
use std::collections::BTreeSet;

/// What was offered where a held reading begins a chord.
#[derive(Serialize)]
pub struct HeldStartOutput {
    /// The slice at which the chord begins.
    pub slice: usize,
    pub start: f64,
    pub measure: String,
    /// The readings offered for the slice, as a span's `offered` gives them for its first slice.
    pub offered: OffersOutput,
    /// The readings offered for the slice once settled, as a span's `settled` gives them.
    pub settled: OffersOutput,
    /// Whether the key of the slice is settled or open, as a span's `key_status` gives it.
    pub key_status: Option<KeyStatusOutput>,
}

/// Returns, in order, the slices at which the reading held after some slice begins a segment
/// and the reading ranked first at the end, whose segments are `top`, does not.
pub fn held_start_slices(analysis: &Analysis, slices: &[Slice], top: &[SegmentReading]) -> Vec<usize> {
    let held = Heard::moments(analysis, slices, 0.0).flat_map(|heard| heard.held_reading());
    let mut starts: BTreeSet<usize> = held.map(|s| s.slices.0).collect();
    for segment in top {
        starts.remove(&segment.slices.0);
    }
    starts.into_iter().collect()
}
