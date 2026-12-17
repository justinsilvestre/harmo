//! The notes heard at each slice: those sounding, and those an implied voice holds after they stop, up to the
//! line's return to them or the end of their turn (docs/design/listener-state.md, decisions 34 and 35).

use super::figure::{Ending, Figures, Return, Turn, figures};
use super::line_notes::{LineNote, LineNotes, line_notes, line_of};
use crate::score::slicing::{Slice, SliceNote};
use std::collections::HashMap;

/// The open point of "Where a turn of a figure ends": whether a turn heard to begin above the turn before it, the
/// figure's bass leaping up, ends the turn before at its first note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    /// The turn before ends only at a return or at a lower note.
    #[default]
    ReturnOrLower,
    /// A turn heard, once it comes back, also ends at its first note every note of the line struck before it.
    RiseEndsTurn,
}

/// What is heard of the texture of a stretch of slices, the same for every history.
#[derive(Clone, Debug, Default)]
pub struct Hearing {
    notes: Vec<LineNote>,
    voices: Vec<ImpliedVoice>,
    /// For each slice, the implied voices that may be heard there, by their index.
    covering: Vec<Vec<u32>>,
}

/// A note heard after it stops, from its release to its line's return to it, unless a turn's end stops it first.
#[derive(Clone, Debug)]
struct ImpliedVoice {
    note: usize,
    returns: usize,
    stops: Vec<Stop>,
}

/// Where a turn's end stops an implied voice, and from which slice on that end is heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub at: usize,
    pub heard_at: usize,
    pub why: StopReason,
}

/// What ended the turn that stops an implied voice, with the slice where that turn began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// The line came back to the turn's first note, or to a step from it.
    Return { turn_began: usize },
    /// The line struck a note below the turn's first note.
    Lower { turn_began: usize },
    /// A turn heard to begin above the one before began here (`Variant::RiseEndsTurn`).
    NextTurn { turn_began: usize },
}

/// A note heard at a slice, and why.
#[derive(Clone, Copy, Debug)]
pub struct HeardNote {
    pub note: SliceNote,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The note sounds in the slice.
    Sounding,
    /// The note stopped, and its line left it by leap and came back to it at slice `returns`, having moved on its
    /// own between: it is heard as an implied voice, sounding from its onset at slice `struck`.
    ImpliedVoice { struck: usize, returns: usize },
}

/// A note whose implied voice a turn's end stops at a slice, so that it is not heard there.
#[derive(Clone, Copy, Debug)]
pub struct StoppedNote {
    pub note: SliceNote,
    pub struck: usize,
    pub stop: Stop,
}

impl Hearing {
    /// Reads the texture of `slices`.
    pub fn new(slices: &[Slice], variant: Variant) -> Hearing {
        let lines = line_notes(slices);
        let figures = figures(slices, &lines);
        let voices = implied_voices(&lines, &figures, variant);
        let mut covering = vec![Vec::new(); slices.len()];
        for (index, voice) in voices.iter().enumerate() {
            for list in &mut covering[lines.notes[voice.note].release..voice.returns] {
                list.push(index as u32);
            }
        }
        Hearing { notes: lines.notes, voices, covering }
    }

    /// Returns the notes heard at slice `at` once slice `report` has sounded: those sounding, lowest first, then
    /// the implied voices whose return has sounded by `report` and whose turn has not ended by then.
    pub fn heard_at(&self, slices: &[Slice], at: usize, report: usize) -> Vec<HeardNote> {
        let sounding = slices[at].notes.iter().map(|&note| HeardNote { note, why: Why::Sounding });
        let implied = self.voices_at(at, report).filter(|(_, stop)| stop.is_none()).map(|(voice, _)| {
            let struck = self.notes[voice.note].onset;
            HeardNote {
                note: self.notes[voice.note].note,
                why: Why::ImpliedVoice { struck, returns: voice.returns },
            }
        });
        sounding.chain(implied).collect()
    }

    /// Returns the implied voices whose return has sounded by `report` but which a turn's end heard by then stops
    /// before slice `at`.
    pub fn stopped_at(&self, at: usize, report: usize) -> Vec<StoppedNote> {
        self.voices_at(at, report)
            .filter_map(|(voice, stop)| {
                let note = &self.notes[voice.note];
                stop.map(|stop| StoppedNote { note: note.note, struck: note.onset, stop })
            })
            .collect()
    }

    /// Returns the implied voices over slice `at` whose return has sounded by `report`, each with the first stop
    /// heard by then that falls at or before `at`.
    fn voices_at(&self, at: usize, report: usize) -> impl Iterator<Item = (&ImpliedVoice, Option<Stop>)> {
        let covering = self.covering.get(at).map_or(&[][..], |c| &c[..]);
        covering.iter().map(|&i| &self.voices[i as usize]).filter(move |v| v.returns <= report).map(
            move |voice| {
                let stop =
                    voice.stops.iter().filter(|s| s.at <= at && s.heard_at <= report).min_by_key(|s| s.at);
                (voice, stop.copied())
            },
        )
    }
}

/// Returns the implied voices of the figures, each with the ends of turns that stop it.
fn implied_voices(lines: &LineNotes, figures: &Figures, variant: Variant) -> Vec<ImpliedVoice> {
    let ending_turn: HashMap<usize, &Turn> = figures.turns.iter().map(|t| (t.end, t)).collect();
    let turn_heard: HashMap<usize, usize> = figures
        .turns
        .iter()
        .filter(|t| t.ending == Ending::Return)
        .map(|t| (t.first, lines.notes[t.end].onset))
        .collect();
    let is_voice = |r: &&Return| r.is_implied_voice && lines.notes[r.note].release < lines.notes[r.by].onset;
    figures
        .returns
        .iter()
        .filter(is_voice)
        .map(|r| {
            let between = notes_between(lines, r.note, lines.notes[r.by].onset);
            let mut stops: Vec<Stop> = between
                .iter()
                .filter_map(|&n| turn_stop(lines, r.note, ending_turn.get(&n).copied()))
                .collect();
            if variant == Variant::RiseEndsTurn {
                stops.extend(between.iter().filter_map(|n| {
                    let heard_at = *turn_heard.get(n)?;
                    let at = lines.notes[*n].onset;
                    Some(Stop { at, heard_at, why: StopReason::NextTurn { turn_began: at } })
                }));
            }
            ImpliedVoice { note: r.note, returns: lines.notes[r.by].onset, stops }
        })
        .collect()
}

/// Returns the notes of `note`'s line struck after it and before slice `until`.
fn notes_between(lines: &LineNotes, note: usize, until: usize) -> Vec<usize> {
    let from = lines.notes[note].onset;
    let strikes = &lines.strikes[&line_of(&lines.notes[note].note)];
    let first = strikes.partition_point(|s| s.slice <= from);
    strikes[first..].iter().take_while(|s| s.slice < until).flat_map(|s| s.notes.iter().copied()).collect()
}

/// Returns where the turn that `turn` ends stops the implied voice of `note`: where the note was struck at or after
/// the turn's first note, and, at a return, after it.
fn turn_stop(lines: &LineNotes, note: usize, turn: Option<&Turn>) -> Option<Stop> {
    let turn = turn?;
    let began = lines.notes[turn.first].onset;
    let struck = lines.notes[note].onset;
    let is_in_turn = began < struck || (turn.first == note && turn.ending == Ending::Lower);
    let at = lines.notes[turn.end].onset;
    let why = match turn.ending {
        Ending::Return => StopReason::Return { turn_began: began },
        Ending::Lower => StopReason::Lower { turn_began: began },
    };
    is_in_turn.then_some(Stop { at, heard_at: at, why })
}
