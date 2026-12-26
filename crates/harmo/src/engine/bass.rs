//! The bass of a chord segment, from which its inversion is read.
//!
//! The bass rules decide the bass of a chord as it begins (`Bass` hooks). With no bass rule a segment has no bass, and
//! its chord is read in root position. Each member that later comes to be the lowest note may be the bass too,
//! and the search holds each as a hypothesis of its own (`engine::search::listener::bass`).

use crate::pitch::Tpc;

/// The bass evidence gathered while a segment is extended slice by slice, kept by the bass rules.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bass {
    /// The note that gives the segment's inversion, as (MIDI number, spelling): as the bass rules decided it where the
    /// segment began, or the member that the segment follows as its bass.
    pub note: Option<(i32, Tpc)>,
    /// Bit i is set once chord member i may be the segment's bass: it has been the lowest note of a slice where no lower
    /// bass is still held (`memory::bass`). One that a leap sets above the bass belongs to an inner voice, not to the bass
    /// line (Kostka, Payne and Almén 2023, p. 115).
    pub possible: u8,
    /// For each member that may be the bass, the MIDI number of the note that last made it so.
    pub possible_midi: [u8; 4],
}

/// A chord tone sounding in a slice, with where it falls.
pub struct BassNote {
    pub midi: i32,
    pub tpc: Tpc,
    /// The chord member: 0 = root, 1 = third, 2 = fifth, 3 = seventh.
    pub member: usize,
    /// Whether the note is the slice's lowest note.
    pub is_slice_bass: bool,
}

impl Bass {
    /// Returns the evidence with one more chord tone heard among the members that may be the bass, given whether
    /// the listener still holds a lower bass than the notes sounding (`BassMemory::remembered`).
    pub fn hear_possible(mut self, note: &BassNote, remembered: bool) -> Bass {
        if note.is_slice_bass && !remembered {
            self.possible |= 1 << note.member;
            self.possible_midi[note.member] = note.midi.clamp(0, 127) as u8;
        }
        self
    }

    /// Returns the bass note that gives the segment's inversion.
    pub fn note(&self) -> Option<(i32, Tpc)> {
        self.note
    }
}
