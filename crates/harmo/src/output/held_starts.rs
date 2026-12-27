//! The held starts of the analysis document: the places where the main line as it stood after some slice
//! begins a chord and the main line does not, with the readings offered there.
//!
//! The readings offered for the spans of the main line are listed with those spans.
//! A listener at a moment may hold a chord that begins elsewhere, and what was offered for it
//! is read here, so that the listener's view needs nothing of the main line.

use super::key::status::KeyStatusOutput;
use super::offers::OffersOutput;
use crate::offers::main_line::MainLine;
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

/// Returns, in order, the slices at which the main line as it stood after some slice begins a segment
/// and the main line, whose segments are `top`, does not.
pub fn held_start_slices(line: &MainLine, slices: &[Slice]) -> Vec<usize> {
    let held = (0..slices.len()).flat_map(|at| line.after(at));
    let mut starts: BTreeSet<usize> = held.map(|chord| chord.span.slices.0).collect();
    for chord in line.whole() {
        starts.remove(&chord.span.slices.0);
    }
    starts.into_iter().collect()
}
