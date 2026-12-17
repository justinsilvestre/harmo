//! The notes of each written line, each with the slice where it is struck and the slice where it stops.

use crate::score::slicing::{Slice, SliceNote};
use std::collections::{BTreeMap, HashMap};

/// A line as the score writes it: a part and a voice within it (docs/design/listener-state.md, decision 33).
pub type Line = (u16, u16);

/// A note as its line plays it.
#[derive(Clone, Copy, Debug)]
pub struct LineNote {
    /// The note as it sounds in the slice where it is struck.
    pub note: SliceNote,
    /// The slice where it is struck.
    pub onset: usize,
    /// The first slice where it no longer sounds, or the number of slices where it sounds to the end of them.
    pub release: usize,
}

/// One moment where a line strikes: the notes it strikes there, by their index among the line notes.
#[derive(Clone, Debug)]
pub struct Strike {
    pub slice: usize,
    pub notes: Vec<usize>,
    /// Whether the line sounds this one note and no other at the slice.
    pub is_single: bool,
}

/// The notes of every line of a stretch of slices.
#[derive(Clone, Debug, Default)]
pub struct LineNotes {
    pub notes: Vec<LineNote>,
    /// Each line's strikes, in order of time.
    pub strikes: BTreeMap<Line, Vec<Strike>>,
    /// For each slice, the lines that strike a pitch there that they did not sound just before.
    pub new_pitches: Vec<Vec<Line>>,
    /// For each slice, the lines that strike a note there, a new pitch or one struck again.
    pub striking: Vec<Vec<Line>>,
}

pub fn line_of(note: &SliceNote) -> Line {
    (note.part, note.voice)
}

/// Returns the notes of each line of `slices`, read from the notes each slice sounds.
pub fn line_notes(slices: &[Slice]) -> LineNotes {
    let notes = struck_notes(slices);
    let mut strikes: BTreeMap<Line, Vec<Strike>> = BTreeMap::new();
    for (index, line_note) in notes.iter().enumerate() {
        let strikes = strikes.entry(line_of(&line_note.note)).or_default();
        match strikes.last_mut().filter(|s| s.slice == line_note.onset) {
            Some(strike) => strike.notes.push(index),
            None => strikes.push(Strike { slice: line_note.onset, notes: vec![index], is_single: false }),
        }
    }
    for (line, strikes) in &mut strikes {
        for strike in strikes {
            let sounding = slices[strike.slice].notes.iter().filter(|n| line_of(n) == *line).count();
            strike.is_single = strike.notes.len() == 1 && sounding == 1;
        }
    }
    let new_pitches = (0..slices.len()).map(|i| lines_striking_new_pitch(slices, i)).collect();
    let striking = slices.iter().map(lines_striking).collect();
    LineNotes { notes, strikes, new_pitches, striking }
}

/// Returns every note struck in the slices, in order of onset and, within a slice, lowest first. A note sounding
/// in the first slice, or in a slice where its line did not sound it just before, counts as struck there.
fn struck_notes(slices: &[Slice]) -> Vec<LineNote> {
    type Sound = (u16, u16, i32);
    let sound = |n: &SliceNote| (n.part, n.voice, n.midi);
    let mut notes: Vec<LineNote> = Vec::new();
    let mut active: HashMap<Sound, usize> = HashMap::new();
    for (index, slice) in slices.iter().enumerate() {
        let goes_on = |key: &Sound| slice.notes.iter().any(|n| sound(n) == *key && !n.attacked);
        active.retain(|key, note| {
            let kept = goes_on(key);
            if !kept {
                notes[*note].release = index;
            }
            kept
        });
        for note in &slice.notes {
            if let std::collections::hash_map::Entry::Vacant(entry) = active.entry(sound(note)) {
                entry.insert(notes.len());
                notes.push(LineNote { note: *note, onset: index, release: slices.len() });
            }
        }
    }
    notes
}

/// Returns the lines that strike, at slice `index`, a pitch they did not sound in the slice before.
fn lines_striking_new_pitch(slices: &[Slice], index: usize) -> Vec<Line> {
    let before = index.checked_sub(1).map_or(&[][..], |i| &slices[i].notes[..]);
    let was_sounding = |n: &SliceNote| before.iter().any(|b| line_of(b) == line_of(n) && b.midi == n.midi);
    let mut lines: Vec<Line> =
        slices[index].notes.iter().filter(|n| n.attacked && !was_sounding(n)).map(line_of).collect();
    lines.sort_unstable();
    lines.dedup();
    lines
}

/// Returns the lines that strike a note at `slice`.
fn lines_striking(slice: &Slice) -> Vec<Line> {
    let mut lines: Vec<Line> = slice.notes.iter().filter(|n| n.attacked).map(line_of).collect();
    lines.sort_unstable();
    lines.dedup();
    lines
}
