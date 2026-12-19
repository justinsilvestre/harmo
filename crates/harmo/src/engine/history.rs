//! The readings that a hypothesis gives an earlier slice, looked up along its path.

use super::model::{ChordHypothesisId, KeyHypothesisId, KeySegment, Reading};
use super::search::Analysis;
use crate::pitch::Tpc;
use crate::theory::chord::Chord;

/// The chord layer's reading of a slice: its chord, and the spelling of the bass that its segment ends with,
/// or has heard so far if the segment is still open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChordReading {
    pub chord: Chord,
    pub bass: Tpc,
}

/// Returns the reading that the hypothesis ending at `hypothesis` assigns to slice `at`.
pub fn reading_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<Reading> {
    segment_at(analysis, hypothesis, at).map(|s| s.reading())
}

/// Returns the chord layer's reading of slice `at` by the chord hypothesis ending at `hypothesis`,
/// with the bass of the segment holding `at` as of the slice the hypothesis ends on.
pub fn chord_reading_at(
    analysis: &Analysis,
    hypothesis: ChordHypothesisId,
    at: usize,
) -> Option<ChordReading> {
    let chord = &analysis.layers.chord;
    let mut segments = chord.path_back(hypothesis).map(|last| chord.get(last).unit);
    let segment = segments.find(|s| s.start as usize <= at)?;
    Some(ChordReading { chord: segment.chord, bass: segment.bass_tpc() })
}

/// Returns the segment that the hypothesis ending at `hypothesis` assigns to slice `at`.
pub fn segment_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<KeySegment> {
    let layers = &analysis.layers;
    layers.key.path_back(hypothesis).map(|last| layers.segment(last)).find(|s| s.heard.start as usize <= at)
}
