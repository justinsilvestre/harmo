//! Whether a new group is heard to begin at a moment, in the search that holds a listener state: what settles a
//! cadence's arrival as the end of a group (docs/design/listener-state.md, "Cadences and phrase endings").
//!
//! A cadence ends a group: "the cadence would usually be the final event in the group" (Caplin 2024, p. 16), and
//! "subphrases frequently end with progressions that could be cadences" (Kostka, Payne and Almén 2023, p. 151).
//! The end of a group is known only once "the subsequent event is heard to initiate a new group" (Caplin 2024,
//! p. 102). Of the cues to grouping, the one read from the notes alone is the gap: Temperley's gap rule prefers
//! boundaries at large inter-onset intervals and large intervals from a note's end to the next onset, and sums the
//! two as the gap after a note (2001, p. 67). No magnitude of gap suffices by itself (p. 67); a gap is a boundary
//! where it is larger than the gaps on either side (Tenney and Polansky's rule, as Temperley gives it, p. 68).
//!
//! Temperley's rule reads a single line (p. 70), and in music of several lines the lines may group in conflicting
//! ways (p. 64). A boundary is heard here only where the texture as a whole leaves the gap: the onsets are those of
//! any line, and the time with no note sounding is the rest. A line that stops while another goes on is no gap.
//!
//! A fermata lengthens the time to the next onset in performance, which the notated durations omit (p. 65; p. 47:
//! in performed input, fermatas are "major fluctuations in tempo"): a listener measures it by "the length of the
//! delay before the expected downbeat" (Rothstein, p. 42). So the onset after a fermata begins a group.

use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::score::slicing::Slice;

/// How far past the slice it judges a rule may hear, in quarter notes.
const LOOK_AHEAD: f64 = 2.0;
const EPSILON: f64 = 1e-6;

/// Reports whether a new group is heard to begin at the slice: a note is struck there after a fermata, or after a
/// gap in the texture larger than the gap before it and the gap after this onset, as heard by the look-ahead.
pub fn begins_group(slices: &[Slice], index: usize) -> bool {
    if !slices.get(index).is_some_and(has_onset) {
        return false;
    }
    let after_fermata = index > 0 && slices[index].phrase > slices[index - 1].phrase;
    if after_fermata && !is_on(Alternative::FermataNoGap) {
        return true;
    }
    let Some(before) = previous_onset(slices, index) else { return false };
    let Some(earlier) = previous_onset(slices, before) else { return false };
    let start = |at: usize| slices[at].start;
    let gap = gap_after(slices, before, start(index));
    let heard_until = start(index) + LOOK_AHEAD;
    let next = next_onset(slices, index, heard_until).map_or(heard_until, start);
    gap > gap_after(slices, earlier, start(before)) + EPSILON
        && gap > gap_after(slices, index, next) + EPSILON
}

/// The gap after the onset at slice `onset`, heard until `next`: the time between the onsets plus the time before
/// `next` in which no note sounds.
fn gap_after(slices: &[Slice], onset: usize, next: f64) -> f64 {
    let release = slices[onset..]
        .iter()
        .take_while(|slice| slice.start < next - EPSILON)
        .filter(|slice| !slice.notes.is_empty())
        .map(|slice| (slice.start + slice.duration).min(next))
        .last()
        .unwrap_or(slices[onset].start);
    (next - slices[onset].start) + (next - release)
}

fn has_onset(slice: &Slice) -> bool {
    slice.notes.iter().any(|note| note.attacked)
}

fn previous_onset(slices: &[Slice], index: usize) -> Option<usize> {
    (0..index).rev().find(|&at| has_onset(&slices[at]))
}

fn next_onset(slices: &[Slice], index: usize, until: f64) -> Option<usize> {
    (index + 1..slices.len())
        .take_while(|&at| slices[at].start < until - EPSILON)
        .find(|&at| has_onset(&slices[at]))
}
