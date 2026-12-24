//! Which of two keys the music goes on in after a cadence, as the notes alone show it (docs/design/listener-state.md, "A
//! key given up"): "the consistent use of accidentals that distinguish the second key from the first key" is among the
//! signs of a modulation (Kostka, Payne and Almén 2023, p. 299).

use crate::engine::model::Category;
use crate::memory::key::key_set::KeySet;
use crate::rules::chord::sounding::state;
use crate::rules::function::vocabulary::interpret;
use crate::rules::key::sign::sounds_foreign_members;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, QUALITIES};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;

/// Returns the chords that the notes sounding at slice `index` state, which `key` has and `other` lacks, their notes
/// foreign to `other` sounding.
fn chords_of_one_key(
    (key, other): (Key, Key),
    (slices, index): (&[Slice], usize),
) -> impl Iterator<Item = Chord> + '_ {
    let notes = &slices[index].notes;
    let on = move |root| QUALITIES.iter().map(move |&quality| Chord::new(root, quality));
    notes.iter().flat_map(move |note| on(note.tpc)).filter(move |&chord| {
        is_diatonic(chord, key)
            && !is_diatonic(chord, other)
            && state(notes, chord)
            && sounds_foreign_members(chord, other, slices, index)
    })
}

/// Reports whether the music stays in the key held at slice `index`: the notes state a chord that it has and the key of the
/// cadence lacks. Upon such an "immediate return to the home key" the cadence is heard again within it (Caplin 2024,
/// p. 121).
pub fn stays_in(held: Key, cadence: Key, at: (&[Slice], usize)) -> bool {
    chords_of_one_key((held, cadence), at).next().is_some()
}

/// Reports whether the music goes on in the key of the cadence at slice `index`: the notes state a chord that it has and
/// the key held lacks, other than an applied chord of the key held, with which "a change of tonic has not taken place"
/// (Kostka, Payne and Almén 2023, p. 256).
fn leaves(held: Key, cadence: Key, at: (&[Slice], usize)) -> bool {
    chords_of_one_key((cadence, held), at).any(|chord| !is_applied(chord, held))
}

/// The keys that the music leaves for the key of a cadence before: those from which it goes on (`leaves`) and in which it
/// does not stay (`stays_in`). Only `KeysLeft::at` makes it, so a key is given up for no other reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeysLeft {
    keys: KeySet,
    cadence: Key,
}

impl KeysLeft {
    /// Returns which of the keys held the music leaves at slice `index` for the key of the cadence, if any.
    pub fn at(held: &[Key], cadence: Key, at: (&[Slice], usize)) -> Option<KeysLeft> {
        let is_left = |key: &Key| !stays_in(*key, cadence, at) && leaves(*key, cadence, at);
        let keys: KeySet = held.iter().copied().filter(is_left).collect();
        (!keys.is_empty()).then_some(KeysLeft { keys, cadence })
    }

    pub fn keys(&self) -> KeySet {
        self.keys
    }

    /// The key of the cadence, in which the music goes on.
    pub fn cadence(&self) -> Key {
        self.cadence
    }
}

fn is_applied(chord: Chord, key: Key) -> bool {
    interpret(key, chord).iter().any(|function| function.category == Category::Applied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_layers::slice_of;
    use crate::pitch::tpc_from_name;
    use crate::theory::key::Mode;

    fn major(tonic: &str) -> Key {
        Key::new(tpc_from_name(tonic).unwrap(), Mode::Major)
    }

    /// The home key C and the key of a cadence G, with the notes named sounding.
    fn is(test: fn(Key, Key, (&[Slice], usize)) -> bool, notes: &[(&str, i32)]) -> bool {
        test(major("C"), major("G"), (&[slice_of(0.0, notes)], 0))
    }

    #[test]
    fn a_chord_that_only_the_new_key_has_leaves_the_key_held() {
        assert!(is(leaves, &[("B", 47), ("D", 62), ("F#", 66)]));
    }

    #[test]
    fn an_applied_chord_of_the_key_held_does_not_leave_it() {
        assert!(!is(leaves, &[("D", 50), ("F#", 66), ("A", 69)]));
    }

    #[test]
    fn a_chord_of_both_keys_decides_nothing() {
        let notes = [("G", 43), ("B", 59), ("D", 62)];
        assert!(!is(leaves, &notes) && !is(stays_in, &notes));
    }

    #[test]
    fn a_chord_that_the_new_key_lacks_stays_in_the_key_held() {
        assert!(is(stays_in, &[("G", 43), ("B", 59), ("D", 62), ("F", 65)]));
    }
}
