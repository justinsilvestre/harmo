//! Reads each line for the figures it plays: where it leaps away from a note and comes back to it, which shows an
//! implied voice (docs/design/listener-state.md, decision 34), and where a turn of the figure ends (decision 35).

use super::line_notes::{Line, LineNotes, Strike};
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::score::slicing::Slice;

/// What a line's figures show: the implied voices and the ends of turns.
#[derive(Clone, Debug, Default)]
pub struct Figures {
    /// The notes heard sounding to the line's return to them.
    pub returns: Vec<Return>,
    /// The turns whose end has been heard.
    pub turns: Vec<Turn>,
}

/// A note that the line leaps away from and comes back to, or to a step from it, by leaps alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Return {
    /// The note left, by its index among the line notes.
    pub note: usize,
    /// The note that comes back to it.
    pub by: usize,
    /// Whether the line moved on its own between them, so that the note is heard sounding to its return.
    pub is_implied_voice: bool,
}

/// A turn of a figure: from its first note to the note that ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    /// The turn's first note, by its index among the line notes.
    pub first: usize,
    /// The note that ends it and begins the next turn.
    pub end: usize,
    pub ending: Ending,
}

/// How a turn ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The line comes back to the first note, or to a step from it, with no note between lower.
    Return,
    /// The line strikes a note below the first note, which began a turn already heard.
    Lower,
}

/// Returns the figures of every line.
pub fn figures(slices: &[Slice], lines: &LineNotes) -> Figures {
    let mut figures = Figures::default();
    for (line, strikes) in &lines.strikes {
        let mut begins_turn = vec![false; strikes.len()];
        for start in 0..strikes.len() {
            scan(slices, lines, (*line, strikes), (start, &mut begins_turn), &mut figures);
        }
    }
    figures
}

/// Follows the line from the strike at `start` until it comes back to its note, steps, strikes a note again,
/// rests, sounds more than one note, or, where the note began a turn already heard, strikes below it.
fn scan(
    slices: &[Slice],
    lines: &LineNotes,
    (line, strikes): (Line, &[Strike]),
    (start, begins_turn): (usize, &mut [bool]),
    figures: &mut Figures,
) {
    let Some(first) = single_note(&strikes[start]) else { return };
    let first_note = &lines.notes[first];
    let (mut moved_alone, mut nothing_lower, mut previous) = (false, true, first);
    for (offset, strike) in strikes[start + 1..].iter().enumerate() {
        let Some(next) = single_note(strike) else { return };
        let next_note = &lines.notes[next];
        let is_contiguous = next_note.onset == lines.notes[previous].release;
        if !is_contiguous || slices[next_note.onset].replaces_ending.is_some() {
            return;
        }
        if !matches!(motion(&lines.notes[previous].note, &next_note.note), Motion::Leap(_)) {
            return;
        }
        moved_alone |= lines.new_pitches[next_note.onset].iter().all(|other| *other == line);
        if matches!(motion(&first_note.note, &next_note.note), Motion::Same | Motion::Step(_)) {
            figures.returns.push(Return { note: first, by: next, is_implied_voice: moved_alone });
            if nothing_lower {
                figures.turns.push(Turn { first, end: next, ending: Ending::Return });
                begins_turn[start + 1 + offset] = true;
            }
            return;
        }
        if next_note.note.midi < first_note.note.midi {
            nothing_lower = false;
            if begins_turn[start] {
                figures.turns.push(Turn { first, end: next, ending: Ending::Lower });
                begins_turn[start + 1 + offset] = true;
                return;
            }
        }
        previous = next;
    }
}

fn single_note(strike: &Strike) -> Option<usize> {
    strike.is_single.then(|| strike.notes[0])
}
