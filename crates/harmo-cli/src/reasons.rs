//! The words for each reason that a step of the engine returns for a reading: one form for each, which the table
//! (`table`) and the trace (`explain::trace`) both use. A form says only what the reason holds. A new reason doesn't
//! compile until it has one.

pub mod chord;
pub mod key;
pub mod offering;

use crate::explain::trace::words::{self, Music};
use harmo::conditions::Condition;
use harmo::pitch::Tpc;
use harmo::score::slicing::SliceNote;

/// What is told of a reason.
pub struct Told {
    /// A few words, for a cell of the table: "D does not sound".
    pub short: String,
    /// A clause without its source, that can stand after a place and a colon.
    pub says: String,
    /// The rule in plain words, its source and its place in the code.
    pub condition: Option<Condition>,
    /// The notes named, each by the slice it was struck at and its place among the notes there.
    pub notes: Vec<(usize, usize)>,
    /// The notes that would have to sound and do not.
    pub silent: Vec<Tpc>,
}

impl Told {
    pub fn new(short: impl Into<String>, says: impl Into<String>, condition: Condition) -> Told {
        let (short, says) = (short.into(), says.into());
        Told { short, says, condition: Some(condition), notes: vec![], silent: vec![] }
    }

    pub fn naming(self, notes: impl IntoIterator<Item = (usize, usize)>) -> Told {
        Told { notes: notes.into_iter().collect(), ..self }
    }

    /// Names the notes given where none is named yet.
    pub fn or_naming(self, notes: impl FnOnce() -> Vec<(usize, usize)>) -> Told {
        if self.notes.is_empty() { self.naming(notes()) } else { self }
    }

    pub fn lacking(self, silent: Vec<Tpc>) -> Told {
        Told { silent, ..self }
    }

    /// The clause with its source.
    pub fn cited(&self) -> String {
        match &self.condition {
            Some(condition) => format!("{} {}", self.says, words::cited(condition)),
            None => self.says.clone(),
        }
    }
}

/// Every note sounding at a slice, each by the slice it was struck at.
pub fn sounding(music: Music, slice: usize) -> Vec<(usize, usize)> {
    music.slices[slice].notes.iter().map(|note| struck_at(music, slice, note)).collect()
}

/// Where a note sounding at a slice was struck: the slice, and its place among the notes there.
pub fn struck_at(music: Music, slice: usize, note: &SliceNote) -> (usize, usize) {
    let is_it = |other: &SliceNote| {
        (other.midi, other.tpc, other.part, other.voice) == (note.midi, note.tpc, note.part, note.voice)
    };
    let place = |slice: usize| music.slices[slice].notes.iter().position(is_it);
    let mut at = (slice, place(slice).unwrap_or(0));
    while at.0 > 0 && !music.slices[at.0].notes[at.1].attacked {
        let Some(before) = place(at.0 - 1) else { break };
        at = (at.0 - 1, before);
    }
    at
}
