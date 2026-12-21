//! Follows a note's own line: the notes of its part and voice before and after it.
//! Where the line sounds several notes at once, the note next to it is the one nearest in pitch.

use super::model::Offset;
use super::slicing::{Slice, SliceNote};

/// The note of a line that comes before or after a sounding note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adjacent {
    /// A note of the line, by the slice where it sounds and its place among that slice's notes.
    /// Before the note, the slice is the last in which the earlier note sounds; after it, the slice in which
    /// the later note is struck.
    Note { slice: usize, index: usize },
    /// The line is silent there: it rests, or the piece begins or ends.
    Silence,
    /// The note goes on past the time asked about, so what follows it is not yet known.
    Beyond,
}

/// Returns whether two notes belong to the same line.
pub fn is_same_line(a: &SliceNote, b: &SliceNote) -> bool {
    a.part == b.part && a.voice == b.voice
}

/// Returns the index of the slice in which `note`, sounding in slice `index`, was struck.
pub fn onset_index(slices: &[Slice], index: usize, note: &SliceNote) -> usize {
    let mut onset = index;
    while onset > 0 && !is_struck(&slices[onset], note) && sounds(&slices[onset - 1], note) {
        onset -= 1;
    }
    onset
}

/// Returns the note of `note`'s line just before it: among the line's notes that stop as it is struck, the one
/// nearest in pitch. Where the note begins a later ending of a repeat, the music before it is the music before
/// the repeat's first ending.
pub fn previous_in_line(slices: &[Slice], index: usize, note: &SliceNote) -> Adjacent {
    let onset = onset_index(slices, index, note);
    let before = match slices[onset].replaces_ending {
        Some(first) => first.checked_sub(1),
        None => onset.checked_sub(1),
    };
    let Some(before) = before else { return Adjacent::Silence };
    let goes_on = |n: &SliceNote| slices[onset].notes.iter().any(|o| is_same_sound(o, n) && !o.attacked);
    let candidates =
        slices[before].notes.iter().enumerate().filter(|(_, n)| is_same_line(n, note) && !goes_on(n));
    nearest(candidates, note).map_or(Adjacent::Silence, |index| Adjacent::Note { slice: before, index })
}

/// Returns the note of `note`'s line before it as `previous_in_line` does, or, where the line rests just before
/// it, the note nearest in pitch among the last the line sounded, if the rest lasts at most `max_rest`.
pub fn previous_across_rest(slices: &[Slice], index: usize, note: &SliceNote, max_rest: Offset) -> Adjacent {
    let previous = previous_in_line(slices, index, note);
    if previous != Adjacent::Silence {
        return previous;
    }
    let onset = onset_index(slices, index, note);
    let start = slices[onset].start;
    let is_near = |i: &usize| start - (slices[*i].start + slices[*i].duration) <= max_rest + 1e-6;
    let mut earlier = (0..onset).rev().take_while(is_near);
    let Some(before) = earlier.find(|&i| slices[i].notes.iter().any(|n| is_same_line(n, note))) else {
        return Adjacent::Silence;
    };
    let candidates = slices[before].notes.iter().enumerate().filter(|(_, n)| is_same_line(n, note));
    nearest(candidates, note).map_or(Adjacent::Silence, |index| Adjacent::Note { slice: before, index })
}

/// Returns whether `note`, sounding in slice `index`, goes on to the end of the slices without being struck
/// again: where the slices stop short of the piece, what follows it is not yet heard.
pub fn sounds_to_end(slices: &[Slice], index: usize, note: &SliceNote) -> bool {
    slices[index + 1..].iter().all(|slice| sounds(slice, note) && !is_struck(slice, note))
}

/// Returns the note of `note`'s line just after it: among the line's notes struck as it stops, the one nearest
/// in pitch, or `Beyond` where it stops after `until`.
pub fn next_in_line(slices: &[Slice], index: usize, note: &SliceNote, until: Offset) -> Adjacent {
    let release =
        (index + 1..slices.len()).find(|&i| is_struck(&slices[i], note) || !sounds(&slices[i], note));
    let end =
        release.map_or_else(|| slices.last().map_or(0.0, |s| s.start + s.duration), |i| slices[i].start);
    if end > until {
        return Adjacent::Beyond;
    }
    let Some(release) = release else { return Adjacent::Silence };
    let candidates =
        slices[release].notes.iter().enumerate().filter(|(_, n)| is_same_line(n, note) && n.attacked);
    nearest(candidates, note).map_or(Adjacent::Silence, |index| Adjacent::Note { slice: release, index })
}

/// Returns the index of the candidate nearest in pitch to `note`, the lower of two as near.
fn nearest<'a>(candidates: impl Iterator<Item = (usize, &'a SliceNote)>, note: &SliceNote) -> Option<usize> {
    candidates.min_by_key(|(_, n)| ((n.midi - note.midi).abs(), n.midi)).map(|(index, _)| index)
}

fn is_same_sound(a: &SliceNote, b: &SliceNote) -> bool {
    is_same_line(a, b) && a.midi == b.midi
}

/// Returns whether the slice sounds the note, struck there or held.
fn sounds(slice: &Slice, note: &SliceNote) -> bool {
    slice.notes.iter().any(|n| is_same_sound(n, note))
}

/// Returns whether the slice strikes the note's pitch in its line.
fn is_struck(slice: &Slice, note: &SliceNote) -> bool {
    slice.notes.iter().any(|n| is_same_sound(n, note) && n.attacked)
}

/// Returns the note of `note`'s line struck next after it stops, where the line rests while other voices sound on,
/// for no longer than the note itself sounded: "a stream may contain two black squares that are separated by white
/// squares (i.e., two notes separated by a rest)", since "streams often do contain rests", but "if the gap between
/// one note and another is long enough, we will hear one stream ending and another one beginning" (Temperley 2001,
/// pp. 97, 100). No length of gap is a boundary in itself; a gap counts by the notes around it (pp. 67–68), so the
/// rest is measured against the note before it. Returns `Beyond` where the rest, no longer than the note so far,
/// still goes on at `until`, and `Silence` where the line stops: it does not go on by then, or every voice rests.
pub fn next_across_rest(slices: &[Slice], index: usize, note: &SliceNote, until: Offset) -> Adjacent {
    let onset = onset_index(slices, index, note);
    let Some(release) =
        (index + 1..slices.len()).find(|&i| is_struck(&slices[i], note) || !sounds(&slices[i], note))
    else {
        return Adjacent::Silence;
    };
    let (end, length) = (slices[release].start, slices[release].start - slices[onset].start);
    for (i, slice) in slices.iter().enumerate().skip(release) {
        if slice.start - end > length + 1e-6 || slice.notes.is_empty() {
            return Adjacent::Silence;
        }
        if slice.start > until {
            return Adjacent::Beyond;
        }
        let candidates = slice.notes.iter().enumerate().filter(|(_, n)| is_same_line(n, note) && n.attacked);
        if let Some(index) = nearest(candidates, note) {
            return Adjacent::Note { slice: i, index };
        }
    }
    Adjacent::Silence
}
