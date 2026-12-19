//! How far before the end of a piece the search still holds more than one past.
//!
//! The hypotheses left at the end are followed back slice by slice, through their parents,
//! until they meet in one hypothesis: their latest common ancestor.
//! Every slice after that ancestor's is held by at least two different hypotheses that last to the end,
//! so the search could still change how it reads that slice.
//! The revision window is the time from the start of the first such slice to the end of the piece.
//! It is 0 when a single hypothesis at the end is left,
//! and the whole piece when the hypotheses left at the end have no common ancestor.

use harmo::engine::layers::Store;
use harmo::engine::model::{ChordHypothesisId, Function, KeyHypothesisId};
use harmo::engine::search::Analysis;
use harmo::score::slicing::Slice;

/// Where the hypotheses left at the end of a piece meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CommonAncestor {
    /// The latest common ancestor is stored at this slice.
    At(usize),
    /// The hypotheses left at the end descend from different hypotheses of the first slice.
    None,
}

/// Returns the revision window of the piece in quarter notes,
/// or `None` when the search left no hypothesis at the end.
pub fn revision_window(analysis: &Analysis, slices: &[Slice]) -> Option<f64> {
    let finals: Vec<KeyHypothesisId> = analysis.settled.clone();
    let last = slices.last()?;
    let end = last.start + last.duration;
    let first_revisable = match common_ancestor(&analysis.layers.key, &finals, slices.len() - 1)? {
        CommonAncestor::At(slice) => slices.get(slice + 1).map_or(end, |s| s.start),
        CommonAncestor::None => slices[0].start,
    };
    Some(end - first_revisable)
}

/// Follows `finals`, stored at slice `last`, back through their parents until they meet,
/// or returns `None` if there are no hypotheses left at the end.
pub fn common_ancestor(
    store: &Store<Function, ChordHypothesisId>,
    finals: &[KeyHypothesisId],
    last: usize,
) -> Option<CommonAncestor> {
    let mut held = distinct(finals.iter().copied());
    let mut slice = last;
    while held.len() > 1 {
        // A history that began again after a slice where every history would have ended meets the others nowhere
        // (`search::listener::key_held`).
        if slice == 0 || held.contains(&KeyHypothesisId::NONE) {
            return Some(CommonAncestor::None);
        }
        held = distinct(held.iter().map(|&hypothesis| store.get(hypothesis).parent));
        slice -= 1;
    }
    (!held.is_empty()).then_some(CommonAncestor::At(slice))
}

fn distinct(hypotheses: impl Iterator<Item = KeyHypothesisId>) -> Vec<KeyHypothesisId> {
    let mut seen: Vec<KeyHypothesisId> = hypotheses.collect();
    seen.sort_by_key(|hypothesis| hypothesis.0);
    seen.dedup();
    seen
}
