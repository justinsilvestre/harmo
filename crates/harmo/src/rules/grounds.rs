//! What a decision was made from (docs/design/explanations.md, "A decision carries what it was made from"): notes heard in
//! the score, and chords that an interpretation held by then. They are different types, so that only a note heard is said
//! to sound.

use crate::engine::model::ChordSegment;
use crate::pitch::{Tpc, pitch_class};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;
use std::num::NonZeroU16;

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
    /// Its place among the notes of the slice, counted from one, so that an `Option` of it takes no more bytes.
    place: NonZeroU16,
    tpc: i16,
}

impl HeardNote {
    /// Finds the first note that `is_it` accepts among those of slice `at`.
    pub fn find(slices: &[Slice], at: usize, is_it: impl Fn(&SliceNote) -> bool) -> Option<HeardNote> {
        let notes = &slices.get(at)?.notes;
        let place = notes.iter().position(is_it)?;
        Some(HeardNote::at(slices, (at, place)))
    }

    /// Returns the note at a place among those of a slice, given as the slice and the place, which must have one.
    pub fn at(slices: &[Slice], (slice, place): (usize, usize)) -> HeardNote {
        let tpc = slices[slice].notes[place].tpc as i16;
        let place = NonZeroU16::new(place as u16 + 1).expect("a slice has fewer notes than that");
        HeardNote { slice: slice as u32, place, tpc }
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

    /// Finds a note of the pitch class of `tpc`, however it is spelled, in the first of the slices given that has one.
    pub fn first_of_class(
        slices: &[Slice],
        among: impl IntoIterator<Item = usize>,
        tpc: Tpc,
    ) -> Option<HeardNote> {
        let class = pitch_class(tpc);
        among.into_iter().find_map(|at| HeardNote::find(slices, at, |note| pitch_class(note.tpc) == class))
    }

    pub fn tpc(self) -> Tpc {
        self.tpc.into()
    }

    /// The slice where it was found.
    pub fn slice(self) -> usize {
        self.slice as usize
    }

    /// Its place among the notes of its slice.
    pub fn place(self) -> usize {
        usize::from(self.place.get()) - 1
    }

    /// The note itself, among the slices in which it was found.
    pub fn note(self, slices: &[Slice]) -> &SliceNote {
        &slices[self.slice()].notes[self.place()]
    }
}

/// A note heard, with the notes just before and after it in its own line, as far as the rule had heard the line. `None`
/// stands where the line rests or the rule had not heard it go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteInLine {
    pub note: HeardNote,
    /// Where the note before last sounds.
    pub before: Option<HeardNote>,
    /// Where the note after is struck.
    pub next: Option<HeardNote>,
}

impl NoteInLine {
    pub fn notes(&self) -> impl Iterator<Item = HeardNote> + use<> {
        self.before.into_iter().chain([self.note]).chain(self.next)
    }
}

/// The notes that a rule found, up to one for each member of a chord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HeardNotes([Option<HeardNote>; 4]);

impl HeardNotes {
    /// Collects one note for each of the spellings, or gives the first for which `find` finds none.
    pub fn all(
        spellings: impl Iterator<Item = Tpc>,
        find: impl Fn(Tpc) -> Option<HeardNote>,
    ) -> Result<HeardNotes, Tpc> {
        let mut notes = HeardNotes::default();
        for (at, tpc) in spellings.enumerate() {
            notes.0[at] = Some(find(tpc).ok_or(tpc)?);
        }
        Ok(notes)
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
