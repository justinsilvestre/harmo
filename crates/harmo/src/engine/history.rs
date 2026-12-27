//! The segment that a hypothesis gives an earlier slice, looked up along its path.

use super::model::{KeyHypothesisId, KeySegment};
use super::search::Analysis;

/// Returns the segment that the hypothesis ending at `hypothesis` assigns to slice `at`.
pub fn segment_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<KeySegment> {
    let layers = &analysis.layers;
    layers.key.path_back(hypothesis).map(|last| layers.segment(last)).find(|s| s.heard.start as usize <= at)
}
