//! The music a listener has heard before a second ending (`cadence.later_ending`).
//!
//! The score writes a repeat's endings one after the other, but in performance a second ending follows the
//! repeated music, in place of the first ending. A listener at the second ending has just heard the music
//! that led into the first ending, so the detector reads the chords before the first ending, not those of
//! the first ending, as the chords before the second.

use crate::engine::model::KeySegment;
use crate::score::slicing::Slice;
use std::ops::Range;

/// The first endings of a piece, each as the range of slices from its first slice to the first slice of the
/// later ending that replaces it, in order of the later endings.
pub(super) type FirstEndings = Vec<Range<usize>>;

/// Returns the first endings of the piece, one for each later ending.
pub fn first_endings(slices: &[Slice]) -> FirstEndings {
    let marked = slices.iter().enumerate();
    marked.filter_map(|(at, slice)| slice.replaces_ending.map(|first| first..at)).collect()
}

/// Returns the first endings that the listener at slice `at` has heard replaced: those whose later ending
/// has begun by then.
pub fn replaced_by(first_endings: &[Range<usize>], at: usize) -> &[Range<usize>] {
    &first_endings[..first_endings.partition_point(|ending| ending.end <= at)]
}

/// Returns whether slice `at` lies in one of the replaced first endings.
pub(super) fn is_replaced(replaced: &[Range<usize>], at: usize) -> bool {
    replaced.iter().any(|ending| ending.contains(&at))
}

/// Returns the bars between two slices as the listener hears them, leaving out the replaced first endings
/// that lie between them.
pub fn bars_between(slices: &[Slice], replaced: &[Range<usize>], from: usize, to: usize) -> usize {
    let skipped: usize = replaced
        .iter()
        .filter(|ending| from < ending.start && ending.end <= to)
        .map(|ending| slices[ending.end].measure - slices[ending.start].measure)
        .sum();
    (slices[to].measure - slices[from].measure).saturating_sub(skipped)
}

/// Returns the segments as the listener at slice `at` has heard them: without the replaced first endings.
/// A segment that runs into a first ending ends where it begins, and one that runs from a first ending into
/// its later ending begins anew there, so a chord that the reading holds across the two endings opens at
/// the later ending as it did at the first.
pub fn heard_segments(
    segments: &[KeySegment],
    slices: &[Slice],
    replaced: &[Range<usize>],
) -> Vec<KeySegment> {
    let mut heard = Vec::with_capacity(segments.len());
    for (index, segment) in segments.iter().enumerate() {
        let start = segment.heard.start as usize;
        let end = segments.get(index + 1).map(|next| next.heard.start as usize);
        let ends_at = slices[start].start + segment.heard.duration;
        let mut pieces = vec![(start, end)];
        for ending in replaced {
            pieces = pieces.into_iter().flat_map(|piece| outside(piece, ending)).collect();
        }
        for (from, to) in pieces {
            let until =
                to.filter(|&to| to < slices.len()).map_or(ends_at, |to| slices[to].start.min(ends_at));
            let mut piece = *segment;
            piece.heard.start = from as u32;
            piece.heard.duration = until - slices[from].start;
            if from != start {
                piece.heard.held_bass = None;
            }
            heard.push(piece);
        }
    }
    heard
}

/// Returns the parts of the slice range `[from, to)` that lie outside the first ending; `to` is `None` for a
/// range that runs on.
fn outside((from, to): (usize, Option<usize>), ending: &Range<usize>) -> Vec<(usize, Option<usize>)> {
    let to_or_end = to.unwrap_or(usize::MAX);
    if to_or_end <= ending.start || from >= ending.end {
        return vec![(from, to)];
    }
    let before = (from < ending.start).then_some((from, Some(ending.start)));
    let after = (to_or_end > ending.end).then_some((ending.end, to));
    before.into_iter().chain(after).collect()
}
