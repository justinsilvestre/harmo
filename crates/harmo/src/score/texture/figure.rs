//! Reads each line for the figures it plays: where it leaps away from a note and comes back to it, which shows an
//! implied voice (docs/design/listener-state.md, decision 34), and where a turn of the figure ends (decision 35).

use super::line_notes::{Line, LineNotes, Strike, line_of};
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::score::slicing::{Slice, SliceNote};

/// What a line's figures show: the implied voices and the ends of turns.
#[derive(Clone, Debug, Default)]
pub struct Figures {
    /// The notes found sounding to the line's return to them.
    pub returns: Vec<Return>,
    /// The turns whose end has been found.
    pub turns: Vec<Turn>,
}

/// A note that the line leaps away from and comes back to, or to a step from it, by leaps alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Return {
    /// The note left, by its index among the line notes.
    pub note: usize,
    /// The note that comes back to it.
    pub by: usize,
    /// Whether every note after the note, up to the return, was struck alone, and the pattern of leaps between
    /// them came round again, so that the note is found sounding to its return.
    pub is_implied_voice: bool,
    /// The slice from which the implied voice is shown: the return's, or the one after it where the pattern comes
    /// round again.
    pub shown_at: usize,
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
    /// The line strikes a note below the first note, which began a turn already found.
    Lower,
}

/// Which notes of other lines, struck between each note of a figure and the next up to its return, tell that the
/// line implies no voice: each note is heard with what follows it, as a bass with its chord struck after the beat
/// (docs/design/listener-state.md, the open point on a bass leaping under chords struck after the beat).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StruckBetween {
    /// None: the notes struck between are not read.
    #[default]
    Ignored,
    /// Any note struck in another line.
    AnyNote,
    /// Two or more pitch classes struck together in other lines at pitches those lines did not sound just before: a
    /// melody doubled in octaves strikes one.
    TwoNewPitches,
}

impl StruckBetween {
    pub fn from_setting(value: f64) -> StruckBetween {
        match value as i64 {
            1 => StruckBetween::AnyNote,
            2 => StruckBetween::TwoNewPitches,
            _ => StruckBetween::Ignored,
        }
    }

    pub fn setting(self) -> f64 {
        match self {
            StruckBetween::Ignored => 0.0,
            StruckBetween::AnyNote => 1.0,
            StruckBetween::TwoNewPitches => 2.0,
        }
    }
}

/// Returns the figures of every line.
pub fn figures(slices: &[Slice], lines: &LineNotes, struck_between: StruckBetween) -> Figures {
    let mut figures = Figures::default();
    for (line, strikes) in &lines.strikes {
        let mut begins_turn = vec![false; strikes.len()];
        let figure = Figure { slices, lines, line: *line, strikes, struck_between };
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
    struck_between: StruckBetween,
}

impl Figure<'_> {
    /// Follows the line from the strike at `start` until it comes back to its note, steps, strikes a note again,
    /// rests, sounds more than one note, or, where the note began a turn already found, strikes below it.
    fn scan(&self, start: usize, begins_turn: &mut [bool], figures: &mut Figures) {
        let Some(first) = single_note(&self.strikes[start]) else { return };
        let notes = &self.lines.notes;
        let (mut all_alone, mut nothing_lower, mut previous) = (true, true, first);
        let mut struck_between_each = self.struck_between != StruckBetween::Ignored;
        for at in start + 1..self.strikes.len() {
            let Some(next) = self.leap_to(previous, at) else { return };
            all_alone &= self.is_struck_alone(notes[next].onset);
            struck_between_each &= self.is_struck_between(notes[previous].onset, notes[next].onset);
            if matches!(motion(&notes[first].note, &notes[next].note), Motion::Same | Motion::Step(_)) {
                let shown_at = self.repeated(start, at);
                let is_implied_voice = all_alone && !struck_between_each && shown_at.is_some();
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
        self.lines.new_pitches[slice].iter().all(|other| *other == self.line)
    }

    /// Reports whether other lines strike, after slice `from` and before slice `until`, the notes that
    /// `struck_between` reads.
    fn is_struck_between(&self, from: usize, until: usize) -> bool {
        (from + 1..until).any(|at| {
            let others = self.slices[at].notes.iter().filter(|n| n.attacked && line_of(n) != self.line);
            match self.struck_between {
                StruckBetween::Ignored => false,
                StruckBetween::AnyNote => others.count() > 0,
                StruckBetween::TwoNewPitches => {
                    let before = &self.slices[at - 1].notes;
                    let is_new =
                        |n: &&SliceNote| !before.iter().any(|b| line_of(b) == line_of(n) && b.midi == n.midi);
                    let mut pitch_classes: Vec<i32> =
                        others.filter(is_new).map(|n| n.midi.rem_euclid(12)).collect();
                    pitch_classes.sort_unstable();
                    pitch_classes.dedup();
                    pitch_classes.len() >= 2
                }
            }
        })
    }

    /// Returns the slice where the pattern of leaps from the strike at `start` to its return at `end` is found to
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
