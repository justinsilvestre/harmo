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
    /// The slice from which the implied voice is shown: the return's, or, where `AloneTest::repetition` asks for
    /// the pattern to come round again, the slice where it does.
    pub shown_at: usize,
}

/// How decision 34's test that a line moves on its own is read, held open by `texture_alt_moves_alone`: each field
/// is one bit of the setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AloneTest {
    /// (a) The pattern of leaps from the note to its return has come round again: the line leapt the same way to
    /// the note as from it, or leaps from the return as it leapt from the note (Temperley 2001, p. 91).
    pub repetition: bool,
    /// (b) Every note after the note, up to its return, is struck alone, not only one of them.
    pub every_note: bool,
    /// (c) A note struck again in another line counts as that line striking with it.
    pub restrike_counts: bool,
    /// With `repetition`, no note need be struck alone.
    pub without_alone: bool,
}

impl AloneTest {
    pub fn from_setting(bits: u8) -> AloneTest {
        AloneTest {
            repetition: bits & 1 != 0,
            every_note: bits & 2 != 0,
            restrike_counts: bits & 4 != 0,
            without_alone: bits & 8 != 0,
        }
    }

    /// Reads whether the notes struck after the note, up to the return, pass, given whether any and whether all of
    /// them were struck alone.
    fn passes(&self, (any, all): (bool, bool)) -> bool {
        self.without_alone || if self.every_note { all } else { any }
    }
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
pub fn figures(slices: &[Slice], lines: &LineNotes, test: AloneTest) -> Figures {
    let mut figures = Figures::default();
    for (line, strikes) in &lines.strikes {
        let mut begins_turn = vec![false; strikes.len()];
        let figure = Figure { slices, lines, line: *line, strikes, test };
        for start in 0..strikes.len() {
            figure.scan(start, &mut begins_turn, &mut figures);
        }
    }
    figures
}

/// One line's strikes, read for its figures.
struct Figure<'a> {
    slices: &'a [Slice],
    lines: &'a LineNotes,
    line: Line,
    strikes: &'a [Strike],
    test: AloneTest,
}

impl Figure<'_> {
    /// Follows the line from the strike at `start` until it comes back to its note, steps, strikes a note again,
    /// rests, sounds more than one note, or, where the note began a turn already heard, strikes below it.
    fn scan(&self, start: usize, begins_turn: &mut [bool], figures: &mut Figures) {
        let Some(first) = single_note(&self.strikes[start]) else { return };
        let notes = &self.lines.notes;
        let (mut alone, mut nothing_lower, mut previous) = ((false, true), true, first);
        for at in start + 1..self.strikes.len() {
            let Some(next) = self.leap_to(previous, at) else { return };
            let is_alone = self.is_struck_alone(notes[next].onset);
            alone = (alone.0 || is_alone, alone.1 && is_alone);
            if matches!(motion(&notes[first].note, &notes[next].note), Motion::Same | Motion::Step(_)) {
                let shown_at =
                    if self.test.repetition { self.repeated(start, at) } else { Some(notes[next].onset) };
                let is_implied_voice = self.test.passes(alone) && shown_at.is_some();
                let shown_at = shown_at.unwrap_or(notes[next].onset);
                figures.returns.push(Return { note: first, by: next, is_implied_voice, shown_at });
                if nothing_lower {
                    figures.turns.push(Turn { first, end: next, ending: Ending::Return });
                    begins_turn[at] = true;
                }
                return;
            }
            if notes[next].note.midi < notes[first].note.midi {
                nothing_lower = false;
                if begins_turn[start] {
                    figures.turns.push(Turn { first, end: next, ending: Ending::Lower });
                    begins_turn[at] = true;
                    return;
                }
            }
            previous = next;
        }
    }

    /// Returns the note of the strike at `at` where the line leaps to it from `previous`, a single note struck as
    /// `previous` stops, with no ending replaced between.
    fn leap_to(&self, previous: usize, at: usize) -> Option<usize> {
        let next = single_note(&self.strikes[at])?;
        let (before, after) = (&self.lines.notes[previous], &self.lines.notes[next]);
        let is_contiguous =
            after.onset == before.release && self.slices[after.onset].replaces_ending.is_none();
        let is_leap = matches!(motion(&before.note, &after.note), Motion::Leap(_));
        (is_contiguous && is_leap).then_some(next)
    }

    fn is_struck_alone(&self, slice: usize) -> bool {
        let striking = if self.test.restrike_counts { &self.lines.striking } else { &self.lines.new_pitches };
        striking[slice].iter().all(|other| *other == self.line)
    }

    /// Returns the slice where the pattern of leaps from the strike at `start` to its return at `end` is heard to
    /// come round again: at the return, where the line came to `start` by the same leaps, or at the strike after
    /// the return, where the line leaps from the return as it leapt from `start`.
    fn repeated(&self, start: usize, end: usize) -> Option<usize> {
        let length = end - start;
        let came_by_same = start >= length
            && (start - length..start)
                .all(|at| self.interval(at).is_some() && self.interval(at) == self.interval(at + length));
        if came_by_same {
            return Some(self.lines.notes[self.strikes[end].notes[0]].onset);
        }
        let leaps_again = self.interval(end).is_some() && self.interval(end) == self.interval(start);
        leaps_again.then(|| self.lines.notes[self.strikes[end + 1].notes[0]].onset)
    }

    /// Returns the interval in semitones by which the line leaps from the strike at `at` to the next.
    fn interval(&self, at: usize) -> Option<i32> {
        let from = single_note(self.strikes.get(at)?)?;
        self.strikes.get(at + 1)?;
        let to = self.leap_to(from, at + 1)?;
        Some(self.lines.notes[to].note.midi - self.lines.notes[from].note.midi)
    }
}
fn single_note(strike: &Strike) -> Option<usize> {
    strike.is_single.then(|| strike.notes[0])
}
