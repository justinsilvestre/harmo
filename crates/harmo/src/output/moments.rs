//! The moments of the analysis document: the reading that the listener held after each slice,
//! given as its changes from the line after the slice before.

use super::analysis::{ReadingOutput, reading_output};
use crate::engine::path::SegmentReading;
use crate::offers::main_line::{MainLine, spans_of};
use crate::score::slicing::Slice;
use serde::Serialize;

/// The main line after one slice: its segments,
/// from the first that the line after the slice before does not have.
/// The earlier segments are those of that reading which begin before the first one listed.
#[derive(Serialize)]
pub struct MomentOutput {
    pub segments: Vec<HeldSegmentOutput>,
}

/// A segment of the main line at a moment.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct HeldSegmentOutput {
    pub start: f64,
    pub end: f64,
    pub reading: ReadingOutput,
}

/// Describes the main line as it stood after each slice, in order.
pub fn moments_output(line: &MainLine, slices: &[Slice]) -> Vec<MomentOutput> {
    let mut held: Vec<SegmentReading> = Vec::new();
    (0..slices.len()).map(|at| moment_output(spans_of(&line.after(at)), &mut held)).collect()
}

/// Describes the main line after the slice heard now, given the line after the slice before,
/// which it then replaces.
fn moment_output(segments: Vec<SegmentReading>, held: &mut Vec<SegmentReading>) -> MomentOutput {
    let kept = shared_segments(held, &segments);
    let moment = MomentOutput { segments: segments[kept..].iter().map(held_segment).collect() };
    *held = segments;
    moment
}

/// Counts the leading segments of `current` that `previous` has with the same start, end and reading.
fn shared_segments(previous: &[SegmentReading], current: &[SegmentReading]) -> usize {
    let is_same = |(a, b): &(&SegmentReading, &SegmentReading)| {
        a.start == b.start
            && a.end == b.end
            && a.label == b.label
            && a.reading.function.category == b.reading.function.category
    };
    previous.iter().zip(current).take_while(is_same).count()
}

pub fn held_segment(segment: &SegmentReading) -> HeldSegmentOutput {
    HeldSegmentOutput {
        start: segment.start,
        end: segment.end,
        reading: reading_output(&segment.label, segment.reading.function.category),
    }
}
