//! The score representation consumed by the engine.

use crate::pitch::Tpc;
use serde::Serialize;

/// Time in quarter notes from the start of the score.
pub type Offset = f64;

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    pub onset: Offset,
    pub duration: Offset,
    pub tpc: Tpc,
    pub midi: i32,
    pub part: u16,
    /// The voice within the part, as MusicXML numbers it (1 when the score gives none).
    /// Voices are numbered across the part's staves, so a piano's left hand usually starts at 5.
    pub voice: u16,
    /// True when the note continues a tied note, so it is not a new attack.
    pub tied_from_previous: bool,
    pub has_fermata: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Measure {
    /// The measure number as written in the score, e.g. "0", "12" or "12a".
    pub number: String,
    pub start: Offset,
    pub duration: Offset,
    pub beats: u32,
    pub beat_type: u32,
}

impl Measure {
    /// The duration implied by the time signature, which pickup measures fall short of.
    pub fn nominal_duration(&self) -> Offset {
        self.beats as f64 * 4.0 / self.beat_type as f64
    }
}

/// A key signature and the time from which it is in force.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct KeySignature {
    pub start: Offset,
    /// The number of sharps (positive) or flats (negative) at sounding pitch,
    /// which is also the TPC of the tonic of the signature's major key.
    pub fifths: Tpc,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Score {
    pub notes: Vec<Note>,
    pub measures: Vec<Measure>,
    /// The times at which a note under a fermata ends, in order and without repeats.
    pub fermata_ends: Vec<Offset>,
    /// The key signatures of the first part, in order of time.
    pub key_signatures: Vec<KeySignature>,
    /// The second and later endings of repeats, in order of time.
    pub later_endings: Vec<LaterEnding>,
}

/// A second or later ending of a repeat. In performance it follows the repeated music in place of the
/// first ending, so the music heard just before it is the music heard just before the first ending.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LaterEnding {
    /// When the first ending of the same repeat begins.
    pub first_start: Offset,
    /// When this ending begins.
    pub start: Offset,
}

impl Score {
    pub fn end(&self) -> Offset {
        self.measures.last().map(|m| m.start + m.duration).unwrap_or(0.0)
    }

    /// Returns the voice that carries the melody: the first voice of the first part, which in the corpora is
    /// the soprano of a chorale, the right hand's upper voice in piano music and the first violin in a quartet.
    pub fn melody_voice(&self) -> Option<u16> {
        self.notes.iter().filter(|note| note.part == 0).map(|note| note.voice).min()
    }

    /// Returns whether the note belongs to the melody (see `melody_voice`).
    pub fn is_melody(&self, note: &Note) -> bool {
        note.part == 0 && Some(note.voice) == self.melody_voice()
    }

    /// Returns the score as heard up to `time`: the notes begun by then, cut off there, and the bars begun by then.
    pub fn heard_until(&self, time: Offset) -> Score {
        const EPSILON: f64 = 1e-6;
        let cut_off = |note: &Note| Note { duration: note.duration.min(time - note.onset), ..note.clone() };
        let begun = |start: Offset| start < time - EPSILON;
        Score {
            notes: self.notes.iter().filter(|note| begun(note.onset)).map(cut_off).collect(),
            measures: self.measures.iter().filter(|m| begun(m.start)).cloned().collect(),
            fermata_ends: self.fermata_ends.iter().copied().filter(|&end| end <= time + EPSILON).collect(),
            key_signatures: self.key_signatures.iter().copied().filter(|k| begun(k.start)).collect(),
            later_endings: self.later_endings.iter().copied().filter(|e| begun(e.start)).collect(),
        }
    }

    /// Returns the score as heard up to the end of its first `bars` bars, or the whole score if it has no more.
    pub fn first_bars(&self, bars: usize) -> Score {
        match self.measures.get(bars) {
            Some(next) => self.heard_until(next.start),
            None => self.clone(),
        }
    }
}
