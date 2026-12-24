//! Whether the music that begins at a moment is a return of music that began an earlier group, so that the moment begins a
//! group of its own rather than closing one.

use super::borne_out::follows_break;
use super::restatement::{FEWEST_ONSETS, onsets};
use crate::rules::key::group_boundary::begins_group;
use crate::score::slicing::{Slice, SliceNote};

/// How long a stretch is compared, in quarter notes.
const COMPARED: f64 = 2.0;
/// How far back the earlier group must have begun, in quarter notes.
const APART: f64 = 4.0;
/// The share of the notes of the longer stretch that both must have.
const SHARED: f64 = 0.8;
const EPSILON: f64 = 1e-6;

/// Returns whether the music from slice `at` on has the same notes, at the same distances, as the music that began an earlier
/// group: one after a fermata, a silence or a gap in the texture, or after a gap in the melody.
pub(super) fn returns(slices: &[Slice], at: usize) -> bool {
    let heard = onsets(slices, slices[at].start, COMPARED);
    if heard.len() < FEWEST_ONSETS {
        return false;
    }
    let is_alike = |earlier: usize| {
        let before = onsets(slices, slices[earlier].start, COMPARED);
        let both = heard.iter().filter(|onset| before.binary_search(onset).is_ok()).count();
        both as f64 >= SHARED * heard.len().max(before.len()) as f64
    };
    let first = slices.iter().position(|slice| !slice.notes.is_empty()).unwrap_or(0);
    let after_gap = melody_groups(slices);
    let begins = |slice: &usize| {
        *slice == first
            || begins_group(slices, *slice)
            || follows_break(slices, *slice)
            || after_gap.contains(slice)
    };
    let last = slices.partition_point(|slice| slice.start <= slices[at].start - APART);
    (0..last).filter(begins).any(is_alike)
}

/// The slices at which the melody begins a group: after a gap larger than those on either side, "the gap rule" on a single
/// line (Temperley 2001, p. 68). The melody is the voice that has sounded highest for longest so far.
fn melody_groups(slices: &[Slice]) -> Vec<usize> {
    let Some(melody) = highest_voice(slices) else { return vec![] };
    let mut notes: Vec<(usize, f64)> = Vec::new();
    for (at, slice) in slices.iter().enumerate() {
        let mut sounding = slice.notes.iter().filter(|note| voice(note) == melody).peekable();
        let (sounds, end) = (sounding.peek().is_some(), slice.start + slice.duration);
        if sounding.any(|note| note.attacked) {
            notes.push((at, end));
        } else if let Some(last) = notes.last_mut().filter(|_| sounds) {
            last.1 = end;
        }
    }
    let gap = |pair: &[(usize, f64)]| {
        let next = slices[pair[1].0].start;
        next - slices[pair[0].0].start + (next - pair[0].1).max(0.0)
    };
    let gaps: Vec<f64> = notes.windows(2).map(gap).collect();
    let is_larger =
        |index: &usize| gaps[*index] > gaps[index - 1] + EPSILON && gaps[*index] > gaps[index + 1] + EPSILON;
    (1..gaps.len().saturating_sub(1)).filter(is_larger).map(|index| notes[index + 1].0).collect()
}

fn voice(note: &SliceNote) -> (u16, u16) {
    (note.part, note.voice)
}

fn highest_voice(slices: &[Slice]) -> Option<(u16, u16)> {
    let mut held: Vec<((u16, u16), f64)> = Vec::new();
    for slice in slices {
        let Some(top) = slice.notes.iter().reduce(|top, note| if note.midi > top.midi { note } else { top })
        else {
            continue;
        };
        match held.iter_mut().find(|(held, _)| *held == voice(top)) {
            Some((_, duration)) => *duration += slice.duration,
            None => held.push((voice(top), slice.duration)),
        }
    }
    held.into_iter().reduce(|a, b| if b.1 > a.1 { b } else { a }).map(|(voice, _)| voice)
}
