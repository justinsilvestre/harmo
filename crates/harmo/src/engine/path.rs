//! Reconstructs the segments of a hypothesis, with their readings, by following its links.

use super::layers::Layers;
use super::model::{KeyHypothesisId, Reading};
use super::search::Analysis;
use crate::score::model::Offset;
use crate::score::slicing::Slice;
use crate::theory::label::Label;

#[derive(Clone, Debug)]
pub struct SegmentReading {
    /// Index of the first slice, and one past the last.
    pub slices: (usize, usize),
    pub start: Offset,
    pub end: Offset,
    pub reading: Reading,
    pub label: Label,
    /// The segment's last hypothesis.
    pub hypothesis: KeyHypothesisId,
}

/// Returns the segments of the hypothesis ending at `hypothesis`, in chronological order.
pub fn segments_of(
    analysis: &Analysis,
    slices: &[Slice],
    hypothesis: KeyHypothesisId,
) -> Vec<SegmentReading> {
    segments_in(&analysis.layers, slices, hypothesis)
}

/// Returns where the readings of two hypotheses part: the start of the first segment of `first` that `second`
/// does not share, or `None` where `second` holds every segment of `first`.
pub fn parted_at(
    analysis: &Analysis,
    slices: &[Slice],
    (first, second): (KeyHypothesisId, KeyHypothesisId),
) -> Option<f64> {
    let paths = [segments_of(analysis, slices, first), segments_of(analysis, slices, second)];
    let shared = paths[0].iter().zip(&paths[1]).take_while(|(a, b)| a.hypothesis == b.hypothesis).count();
    paths[0].get(shared).map(|segment| segment.start)
}

/// Returns the segments of the hypothesis of `layers` ending at `hypothesis`, in chronological order.
pub fn segments_in(layers: &Layers, slices: &[Slice], hypothesis: KeyHypothesisId) -> Vec<SegmentReading> {
    let mut segments: Vec<SegmentReading> =
        layers.key.path_back(hypothesis).map(|last| segment_reading(layers, slices, last)).collect();
    segments.reverse();
    segments
}

/// Returns the segments of the hypothesis of `layers` ending at `hypothesis` that end after `after`,
/// in chronological order. It walks back only as far as those segments, however long the piece.
pub fn segments_ending_after(
    layers: &Layers,
    slices: &[Slice],
    hypothesis: KeyHypothesisId,
    after: Offset,
) -> Vec<SegmentReading> {
    let mut segments: Vec<SegmentReading> = layers
        .key
        .path_back(hypothesis)
        .map(|last| segment_reading(layers, slices, last))
        .take_while(|segment| segment.end > after)
        .collect();
    segments.reverse();
    segments
}

/// Returns the segment whose last hypothesis is `last`.
fn segment_reading(layers: &Layers, slices: &[Slice], last: KeyHypothesisId) -> SegmentReading {
    let segment = layers.segment(last);
    let (first, end) = (segment.heard.start as usize, layers.chord_hypothesis_of(last).reads as usize + 1);
    let last_slice = &slices[end - 1];
    SegmentReading {
        slices: (first, end),
        start: slices[first].start,
        end: last_slice.start + last_slice.duration,
        reading: segment.reading(),
        label: segment.label(),
        hypothesis: last,
    }
}

/// Returns the segments of the reading ranked first at the end: the hypothesis ranked first at the end, ranked after the whole piece.
pub fn settled_segments(analysis: &Analysis, slices: &[Slice]) -> Vec<SegmentReading> {
    analysis
        .settled
        .first()
        .map(|&(hypothesis, _)| segments_of(analysis, slices, hypothesis))
        .unwrap_or_default()
}

/// Returns the segment of the hypothesis ending at `hypothesis` that covers slice `at`.
pub fn segment_covering(
    analysis: &Analysis,
    slices: &[Slice],
    hypothesis: KeyHypothesisId,
    at: usize,
) -> Option<SegmentReading> {
    let layers = &analysis.layers;
    let last =
        layers.key.path_back(hypothesis).find(|&last| layers.segment(last).heard.start as usize <= at)?;
    Some(segment_reading(layers, slices, last))
}
