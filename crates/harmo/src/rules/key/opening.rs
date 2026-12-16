//! The key at the opening, on trial in the search that holds a listener state (`--listener-state 1`).
//!
//! Before any key is held, a listener holds the keys whose scale holds the chords heard so far, one unsettled
//! reading. This is the elimination model of Longuet-Higgins and Steedman as Temperley describes it, which
//! "eliminates all keys whose scales do not contain that pitch" and, where a step would eliminate every key,
//! undoes it (Temperley 2001, p. 169). A minor key's scale has both forms of its sixth and seventh degrees.
//! Temperley's objection to that model, which finds the key of a melody from its opening, is that it "cannot handle
//! chromatic notes": "the chromatic notes in figure 7.1a (F# and D#) do not prevent a strong implication of C
//! major" (p. 169). On trial, a note outside the chord a listener hears rules no key out; the members of that chord do.

use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::Key;

/// Reports whether the key stays an opening reading of a listener who hears the chord at the slice: its scale holds
/// every note sounding there, or, on trial (`Alternative::OpeningChordTones`), every member of the chord sounding.
pub fn fits_opening(key: Key, chord: Chord, slice: &Slice) -> bool {
    match is_on(Alternative::OpeningChordTones) {
        true => holds_chord_tones(key, chord, slice),
        false => holds_notes(key, slice),
    }
}

/// Reports whether the key's scale holds every note sounding in the slice.
pub fn holds_notes(key: Key, slice: &Slice) -> bool {
    slice.notes.iter().all(|note| key.is_scale_tone(note.tpc))
}

/// Reports whether the key's scale holds every note sounding in the slice that is a member of the chord.
fn holds_chord_tones(key: Key, chord: Chord, slice: &Slice) -> bool {
    let members = slice.notes.iter().filter(|note| chord.member_index(note.tpc).is_some());
    members.into_iter().all(|note| key.is_scale_tone(note.tpc))
}

/// Reports whether the key's scale holds every note sounding from the first slice up to slice `last`.
pub fn holds_notes_so_far(key: Key, slices: &[Slice], last: usize) -> bool {
    slices.iter().take(last + 1).all(|slice| holds_notes(key, slice))
}
