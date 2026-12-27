//! The words for each reason that a step of the engine returns for a reading: one form for each, which the table
//! (`table`) and the trace (`explain::trace`) both use. A form says only what the reason holds. A new reason doesn't
//! compile until it has one.

pub mod chord;
pub mod key;
pub mod offering;

use crate::explain::trace::words::{self, Music};
use harmo::conditions::Condition;
use harmo::pitch::Tpc;
use harmo::rules::grounds::HeardNote;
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

    /// Marks the notes heard, each where it was struck.
    pub fn naming(self, notes: impl IntoIterator<Item = HeardNote>, music: Music) -> Told {
        Told { notes: notes.into_iter().map(|note| struck_at(music, note)).collect(), ..self }
    }

    /// Marks every note sounding at a slice.
    pub fn naming_all(self, at: usize, music: Music) -> Told {
        let notes = 0..music.slices[at].notes.len();
        self.naming(notes.map(|place| HeardNote::at(music.slices, (at, place))), music)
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

/// Where a note heard was struck: the slice, and its place among the notes there.
pub fn struck_at(music: Music, heard: HeardNote) -> (usize, usize) {
    let note = heard.note(music.slices);
    let is_it = |other: &SliceNote| {
        (other.midi, other.tpc, other.part, other.voice) == (note.midi, note.tpc, note.part, note.voice)
    };
    let place = |slice: usize| music.slices[slice].notes.iter().position(is_it);
    let mut at = (heard.slice(), heard.place());
    while at.0 > 0 && !music.slices[at.0].notes[at.1].attacked {
        let Some(before) = place(at.0 - 1) else { break };
        at = (at.0 - 1, before);
    }
    at
}

/// Names notes heard, each spelling once, those of one place together: "F♯ and A at m. 1, beat 1 and C♯ at m. 1, beat 2".
pub fn placed(notes: impl IntoIterator<Item = HeardNote>, music: Music) -> String {
    let mut told: Vec<HeardNote> = Vec::new();
    let mut places: Vec<(usize, Vec<String>)> = Vec::new();
    for note in notes {
        if told.iter().any(|other| other.tpc() == note.tpc()) {
            continue;
        }
        told.push(note);
        let name = words::pitch(note.tpc());
        match places.iter_mut().find(|(slice, _)| *slice == note.slice()) {
            Some((_, names)) => names.push(name),
            None => places.push((note.slice(), vec![name])),
        }
    }
    places.sort_by_key(|(slice, _)| *slice);
    let at = |(slice, names): &(usize, Vec<String>)| {
        format!("{} at {}", words::listed(names), music.place(*slice))
    };
    words::listed(&places.iter().map(at).collect::<Vec<_>>())
}
