//! The notes found at each slice: those sounding, and those an implied voice holds after they stop, up to the
//! line's return to them or the end of their turn (docs/design/listener-state.md, decisions 34 and 35).

use super::figure::{Ending, Figures, Return, Turn, figures};
use super::line_notes::{Line, LineNote, LineNotes, line_notes, line_of};
use super::voices::{VoiceNote, Voices};
use crate::score::slicing::{Slice, SliceNote};
use std::collections::{BTreeMap, HashMap};

/// The texture analysis of a stretch of slices, the same for every history.
#[derive(Clone, Debug, Default)]
pub struct TextureAnalysis {
    notes: Vec<LineNote>,
    voices: Vec<ImpliedVoice>,
    /// For each slice, the implied voices that may be found there, by their index.
    covering: Vec<Vec<u32>>,
    /// Each line's turns, by the slices of their first note and of the note that ends them.
    turns: BTreeMap<Line, Vec<(usize, usize)>>,
    /// The notes next to each note in its implied voice.
    neighbours: Voices,
}

/// A note found after it stops, from its release to its line's return to it, unless a turn's end stops it first.
#[derive(Clone, Debug)]
struct ImpliedVoice {
    note: usize,
    returns: usize,
    shown_at: usize,
    stops: Vec<Stop>,
}

/// Where a turn's end stops an implied voice, and from which slice on that end is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub at: usize,
    pub known_from: usize,
    pub why: StopReason,
}

/// What ended the turn that stops an implied voice, with the slice where that turn began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// The line came back to the turn's first note, or to a step from it.
    Return { turn_began: usize },
    /// The line struck a note below the turn's first note.
    Lower { turn_began: usize },
    /// A turn begun above the note, before the line struck below it, came back to its first note: the figure's bass
    /// leapt up.
    NextTurn { turn_began: usize },
}

/// A note found at a slice, and why.
#[derive(Clone, Copy, Debug)]
pub struct TextureNote {
    pub note: SliceNote,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The note sounds in the slice.
    Sounding,
    /// The note stopped, and its line left it by leap and came back to it at slice `returns`, having moved on its
    /// own between: it sounds as an implied voice, sounding from its onset at slice `struck`.
    ImpliedVoice { struck: usize, returns: usize },
}

/// A note whose implied voice a turn's end stops at a slice, so that it is not found there.
#[derive(Clone, Copy, Debug)]
pub struct StoppedNote {
    pub note: SliceNote,
    pub struck: usize,
    pub stop: Stop,
}

impl TextureAnalysis {
    /// Reads the texture of `slices`.
    pub fn new(slices: &[Slice]) -> TextureAnalysis {
        let lines = line_notes(slices);
        let figures = figures(slices, &lines);
        let voices = implied_voices(&lines, &figures);
        let mut turns: BTreeMap<Line, Vec<(usize, usize)>> = BTreeMap::new();
        for turn in &figures.turns {
            let (first, end) = (&lines.notes[turn.first], &lines.notes[turn.end]);
            turns.entry(line_of(&first.note)).or_default().push((first.onset, end.onset));
        }
        let neighbours = Voices::new(&lines, &figures);
        let mut covering = vec![Vec::new(); slices.len()];
        for (index, voice) in voices.iter().enumerate() {
            for list in &mut covering[lines.notes[voice.note].release..voice.returns] {
                list.push(index as u32);
            }
        }
        TextureAnalysis { notes: lines.notes, voices, covering, turns, neighbours }
    }

    /// Returns the slice where the first note of `line`'s turn that holds slice `at` was struck, among the turns
    /// whose end has sounded by slice `report`: the earliest, where one lies inside another.
    pub fn turn_began(&self, line: Line, at: usize, report: usize) -> Option<usize> {
        let turns = self.turns.get(&line)?;
        let holds = |&&(first, end): &&(usize, usize)| first <= at && at < end && end <= report;
        turns.iter().filter(holds).map(|&(first, _)| first).min()
    }

    /// Returns the notes found at slice `at` once slice `report` has sounded: those sounding, lowest first, then
    /// the implied voices shown by `report` and whose turn has not ended by then.
    pub fn notes_at(&self, slices: &[Slice], at: usize, report: usize) -> Vec<TextureNote> {
        let sounding = slices[at].notes.iter().map(|&note| TextureNote { note, why: Why::Sounding });
        let implied = self.voices_at(at, report).filter(|(_, stop)| stop.is_none()).map(|(voice, _)| {
            let struck = self.notes[voice.note].onset;
            TextureNote {
                note: self.notes[voice.note].note,
                why: Why::ImpliedVoice { struck, returns: voice.returns },
            }
        });
        sounding.chain(implied).collect()
    }

    /// Returns the note after a note, given by the slice where it is struck, in its own implied voice, where that
    /// voice is shown by slice `report`.
    pub fn next_in_voice(&self, struck: (usize, &SliceNote), report: usize) -> Option<VoiceNote> {
        self.neighbours.next(&self.notes, struck, report)
    }

    /// Returns the note before a note, given by the slice where it is struck, in its own implied voice, where that
    /// voice is shown by slice `report`.
    pub fn previous_in_voice(&self, struck: (usize, &SliceNote), report: usize) -> Option<VoiceNote> {
        self.neighbours.previous(&self.notes, struck, report)
    }

    /// Returns the implied voices shown by `report` but which a turn's end found by then stops
    /// before slice `at`.
    pub fn stopped_at(&self, at: usize, report: usize) -> Vec<StoppedNote> {
        self.voices_at(at, report)
            .filter_map(|(voice, stop)| {
                let note = &self.notes[voice.note];
                stop.map(|stop| StoppedNote { note: note.note, struck: note.onset, stop })
            })
            .collect()
    }

    /// Returns the implied voices over slice `at` shown by `report`, each with the first stop
    /// found by then that falls at or before `at`.
    fn voices_at(&self, at: usize, report: usize) -> impl Iterator<Item = (&ImpliedVoice, Option<Stop>)> {
        let covering = self.covering.get(at).map_or(&[][..], |c| &c[..]);
        covering.iter().map(|&i| &self.voices[i as usize]).filter(move |v| v.shown_at <= report).map(
            move |voice| {
                let stop =
                    voice.stops.iter().filter(|s| s.at <= at && s.known_from <= report).min_by_key(|s| s.at);
                (voice, stop.copied())
            },
        )
    }
}

/// Returns the implied voices of the figures, each with the ends of turns that stop it.
fn implied_voices(lines: &LineNotes, figures: &Figures) -> Vec<ImpliedVoice> {
    let ending_turn: HashMap<usize, &Turn> = figures.turns.iter().map(|t| (t.end, t)).collect();
    let turn_known: HashMap<usize, usize> = figures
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
            stops.extend(higher_turns(lines, r.note, &between).filter_map(|n| {
                let known_from = *turn_known.get(&n)?;
                let at = lines.notes[n].onset;
                Some(Stop { at, known_from, why: StopReason::NextTurn { turn_began: at } })
            }));
            ImpliedVoice { note: r.note, returns: lines.notes[r.by].onset, shown_at: r.shown_at, stops }
        })
        .collect()
}

/// Returns the notes of `between`, those of `note`'s line struck after it and before its return, that may begin a
/// turn ending it: where the line strikes a note below `note` before the return, those struck before that lower
/// note; where it does not, the turns lie inside `note`'s own turn and end nothing.
fn higher_turns<'a>(
    lines: &'a LineNotes,
    note: usize,
    between: &'a [usize],
) -> impl Iterator<Item = usize> + 'a {
    let pitch = lines.notes[note].note.midi;
    let lower = between.iter().position(|&n| lines.notes[n].note.midi < pitch);
    between[..lower.unwrap_or(0)].iter().copied()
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
    is_in_turn.then_some(Stop { at, known_from: at, why })
}
