//! What a decision was made from (docs/design/explanations.md, "A decision carries what it was made from"): notes heard in
//! the score, and chords that an interpretation held by then. They are different types, so that only a note heard is said
//! to sound.

use crate::engine::model::ChordSegment;
use crate::pitch::Tpc;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;

/// A chord that an interpretation holds, with the slice where it began there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChordHeld {
    pub chord: Chord,
    pub start: usize,
}

impl ChordHeld {
    pub fn of(segment: &ChordSegment) -> ChordHeld {
        ChordHeld { chord: segment.chord, start: segment.start as usize }
    }
}

/// A note heard, with its place. It is made only by finding the note among those of a slice, so that a note said to
/// sound does sound there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeardNote {
    slice: u32,
    /// Its place among the notes of the slice.
    place: u32,
    tpc: Tpc,
}

impl HeardNote {
    /// Finds the first note that `is_it` accepts among those of slice `at`.
    pub fn find(slices: &[Slice], at: usize, is_it: impl Fn(&SliceNote) -> bool) -> Option<HeardNote> {
        let notes = &slices.get(at)?.notes;
        let place = notes.iter().position(is_it)?;
        Some(HeardNote { slice: at as u32, place: place as u32, tpc: notes[place].tpc })
    }

    /// Finds the lowest note of slice `at`.
    pub fn lowest(slices: &[Slice], at: usize) -> Option<HeardNote> {
        let lowest = slices.get(at)?.bass()?;
        HeardNote::find(slices, at, |note| std::ptr::eq(note, lowest))
    }

    /// Finds a note of the spelling in the first of the slices given that has one.
    pub fn first(slices: &[Slice], among: impl IntoIterator<Item = usize>, tpc: Tpc) -> Option<HeardNote> {
        among.into_iter().find_map(|at| HeardNote::find(slices, at, |note| note.tpc == tpc))
    }

    pub fn tpc(self) -> Tpc {
        self.tpc
    }

    /// The slice where it was found.
    pub fn slice(self) -> usize {
        self.slice as usize
    }

    /// The note itself, among the slices in which it was found.
    pub fn note(self, slices: &[Slice]) -> &SliceNote {
        &slices[self.slice()].notes[self.place as usize]
    }
}

/// The notes that a rule found, up to one for each member of a chord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HeardNotes([Option<HeardNote>; 4]);

impl HeardNotes {
    /// Collects one note for each of the spellings, or `None` where `find` finds none for one of them.
    pub fn all(
        spellings: impl Iterator<Item = Tpc>,
        find: impl Fn(Tpc) -> Option<HeardNote>,
    ) -> Option<HeardNotes> {
        let mut notes = HeardNotes::default();
        for (at, tpc) in spellings.enumerate() {
            notes.0[at] = Some(find(tpc)?);
        }
        Some(notes)
    }

    /// Collects the notes given, up to four.
    pub fn found(notes: impl Iterator<Item = HeardNote>) -> HeardNotes {
        let mut found = HeardNotes::default();
        found.0.iter_mut().zip(notes).for_each(|(place, note)| *place = Some(note));
        found
    }

    pub fn iter(&self) -> impl Iterator<Item = HeardNote> + '_ {
        self.0.iter().flatten().copied()
    }
}
