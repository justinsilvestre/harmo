//! The moments of the analysis document: the reading that the listener held after each slice,
//! given as its changes from the reading held after the slice before.

use super::analysis::{ReadingOutput, reading_output};
use crate::engine::path::SegmentReading;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::score::slicing::Slice;
use serde::Serialize;

/// The reading held after one slice: the segments of the best hypothesis of the beam,
/// from the first that the reading held after the slice before does not have.
/// The earlier segments are those of that reading which begin before the first one listed.
#[derive(Serialize)]
pub struct MomentOutput {
    pub segments: Vec<HeldSegmentOutput>,
}

/// A segment of the reading held at a moment.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct HeldSegmentOutput {
    pub start: f64,
    pub end: f64,
    pub reading: ReadingOutput,
}

/// Describes the reading held after each slice, in order.
pub fn moments_output(analysis: &Analysis, slices: &[Slice]) -> Vec<MomentOutput> {
    let mut held: Vec<SegmentReading> = Vec::new();
    let moments = Heard::moments(analysis, slices, 0.0);
    moments.map(|heard| moment_output(&heard, &mut held)).collect()
}

/// Describes the reading held after the slice heard now, given the reading held after the slice before,
/// which it then replaces.
fn moment_output(heard: &Heard, held: &mut Vec<SegmentReading>) -> MomentOutput {
    let segments = heard.held_reading();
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
