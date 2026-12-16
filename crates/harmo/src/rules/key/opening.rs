//! The key at the opening, on trial in the search that holds a listener state (`--listener-state 1`).
//!
//! Before any key is held, a listener holds the keys whose scale holds the notes heard so far, one unsettled
//! reading. This is the elimination model of Longuet-Higgins and Steedman as Temperley describes it, which
//! "eliminates all keys whose scales do not contain that pitch" and, where a step would eliminate every key,
//! undoes it (Temperley 2001, p. 169). A minor key's scale has both forms of its sixth and seventh degrees.
//! Temperley's objection that a chromatic note does not eliminate a key in perception (p. 169) concerns a key
//! already held, not the opening.

use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::Key;

/// Reports whether the key's scale holds every note sounding in the slice.
pub fn holds_notes(key: Key, slice: &Slice) -> bool {
    slice.notes.iter().all(|note| key.is_scale_tone(note.tpc))
}

/// Reports whether the key's scale holds every note sounding from the first slice up to slice `last`.
pub fn holds_notes_so_far(key: Key, slices: &[Slice], last: usize) -> bool {
    slices.iter().take(last + 1).all(|slice| holds_notes(key, slice))
}

/// Reports whether the notes sounding in the slice state the tonic triad `chord`: every note is one of its members,
/// and, for a cadence, its root is the lowest. A sign that settles the opening reading is heard in the notes, not
/// in one history's reading of them (docs/design/listener-state.md, "The key at the opening"). A cadence's final
/// tonic "appears as a consonant triad in root position", a requirement that "must completely obtain"
/// (Caplin 2024, p. 62), and harmonies over a pedal have "their bass notes ... replaced by the pedal" (Caplin 2024,
/// list of symbols), so a tonic heard over another bass, or beside a note that is no member of it, settles nothing.
pub fn states_tonic(chord: Chord, slice: &Slice, root_position: bool) -> bool {
    let members = |tpc| chord.members().any(|member| member == tpc);
    let in_root = !root_position || slice.bass().is_some_and(|note| note.tpc == chord.root);
    in_root && slice.notes.iter().all(|note| members(note.tpc))
}
