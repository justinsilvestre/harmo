//! An upper-bound probe on segmentation, not a rule of the analysis: it rewards a chord hypothesis
//! for opening a new segment where the main analyst's chord changes, whatever chord it opens,
//! to measure what hearing every such change would buy.
//! It reads the ground truth, so it is only switched on by `bench --oracle boundary...`
//! and is never part of the rule catalog.

use harmo::engine::chord::hooks::{ChordHook, ChordTransitionContext};
use harmo::engine::rule::{Hook, Rule, Topic};
use harmo::score::frames::FRAME;
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;
use std::cell::RefCell;

pub const RULES: &[Rule] = &[Rule {
    id: "probe.oracle_boundary",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Probe only: rewards opening a chord segment within a sixteenth note \
              of each change of the main analyst's chord.",
    citations: &[],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[],
    hooks: &[Hook::Chord(ChordHook::Transition(reward))],
}];

/// How far from an analyst's change a new segment may open and still count, in quarter notes.
pub const TOLERANCE: f64 = 0.25;

thread_local! {
    /// The address and length of the slices of the piece being analyzed on this thread,
    /// and for each slice the index of the analyst's change it lies near, if any.
    static MARKS: RefCell<(usize, usize, Vec<Option<u32>>)> = const { RefCell::new((0, 0, Vec::new())) };
}

/// Reports whether an oracle mode is one of this probe's:
/// - `boundary`: rewards a new segment near each change of the analyst's root;
/// - `boundary-chord`: near each change of root, quality or inversion;
/// - either with `-both` (`boundary-both`, `boundary-chord-both`): also charges a new segment
///   that opens near no change.
pub fn is_boundary_mode(mode: &str) -> bool {
    matches!(mode, "boundary" | "boundary-both" | "boundary-chord" | "boundary-chord-both")
}

fn mode() -> &'static str {
    crate::oracle::mode()
}

/// Reports whether two successive analyst labels differ in what the mode counts as a change.
pub fn is_change(before: &Label, after: &Label) -> bool {
    let is_chord_mode = mode().starts_with("boundary-chord");
    let chord_of = |l: &Label| (l.root, l.quality, l.inversion);
    if is_chord_mode { chord_of(before) != chord_of(after) } else { before.root != after.root }
}

/// Returns the frames at which a sequence of labels changes, by the mode's measure.
/// A frame next to an unlabeled one is not a change.
pub fn change_frames(labels: &[Option<Label>]) -> Vec<usize> {
    let is_change_at =
        |f: usize| matches!((&labels[f - 1], &labels[f]), (Some(a), Some(b)) if is_change(a, b));
    (1..labels.len()).filter(|&f| is_change_at(f)).collect()
}

/// Prepares the probe for a piece about to be analyzed on this thread.
pub fn install(piece: &BenchPiece) {
    let times: Vec<f64> = change_frames(&piece.analyses[0].1).iter().map(|&f| f as f64 * FRAME).collect();
    let marks = piece.slices.iter().map(|s| nearest_change(&times, s.start)).collect();
    MARKS.with(|m| *m.borrow_mut() = (piece.slices.as_ptr() as usize, piece.slices.len(), marks));
}

fn nearest_change(times: &[f64], start: f64) -> Option<u32> {
    let distance = |i: &usize| (times[*i] - start).abs();
    let near = (0..times.len()).filter(|i| distance(i) <= TOLERANCE + 1e-6);
    near.min_by(|a, b| distance(a).total_cmp(&distance(b))).map(|i| i as u32)
}

/// Returns the mark of a slice of the installed piece, or `None` if the slice is not one of its slices.
fn mark_of(slice: &Slice) -> Option<Option<u32>> {
    MARKS.with(|m| {
        let (base, len, marks) = &*m.borrow();
        let offset = (slice as *const Slice as usize).checked_sub(*base)? / size_of::<Slice>();
        (offset < *len).then(|| marks[offset])
    })
}

/// Rewards the first new segment near each analyst change,
/// and in the `-both` modes charges a new segment near none.
fn reward(context: &ChordTransitionContext, _: &[f64]) -> f32 {
    let Some(previous) = context.previous else { return 0.0 };
    let Some(mark) = mark_of(context.slice) else { return 0.0 };
    let first_slice = context.history.slices.get(previous.start as usize);
    let previous_mark = first_slice.and_then(mark_of).flatten();
    match mark {
        Some(change) if previous_mark != Some(change) => 1.0,
        Some(_) => 0.0,
        None if mode().ends_with("-both") => -1.0,
        None => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slice_within_a_sixteenth_of_two_changes_takes_the_nearer() {
        assert_eq!(nearest_change(&[1.0, 1.375], 1.25), Some(1));
    }

    #[test]
    fn a_slice_further_than_a_sixteenth_from_every_change_has_no_mark() {
        assert_eq!(nearest_change(&[1.0, 2.0], 1.5), None);
    }
}
