//! Which of two keys the music goes on in after a cadence, as the notes alone show it (docs/design/listener-state.md, "A
//! key given up"): "the consistent use of accidentals that distinguish the second key from the first key" is among the
//! signs of a modulation (Kostka, Payne and Almén 2023, p. 299).

use crate::engine::model::Category;
use crate::memory::key::key_set::KeySet;
use crate::rules::chord::sounding::state;
use crate::rules::function::vocabulary::interpret;
use crate::rules::key::in_play::lead_of;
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
/// does not stay (`stays_in`), or those of the first signs at the opening, once the music returns to the key whose tonic
/// opened it. Only `KeysLeft::at` and `KeysLeft::for_opening_tonic` make it, so a key is given up for no other reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeysLeft {
    keys: KeySet,
    to: Key,
    why: Left,
}

/// Why a key is given up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// The music went on in the key of a cadence.
    Cadence,
    /// The music returned to the key whose tonic opened it.
    OpeningTonic,
}

impl KeysLeft {
    /// Returns which of the keys held the music leaves at slice `index` for the key of the cadence, if any.
    pub fn at(held: &[Key], cadence: Key, at: (&[Slice], usize)) -> Option<KeysLeft> {
        let is_left = |key: &Key| !stays_in(*key, cadence, at) && leaves(*key, cadence, at);
        let keys: KeySet = held.iter().copied().filter(is_left).collect();
        (!keys.is_empty()).then_some(KeysLeft { keys, to: cadence, why: Left::Cadence })
    }

    /// Returns which of the keys that signs settled the opening on the music leaves at slice `index` for the key whose tonic
    /// opened it, if any: those that lack a dominant of the opening key which the notes state. A temporary key reverts to the
    /// main one where the latter's own form of a degree is restored in its dominant seventh, which "has so strong a drive
    /// toward I that the listener is prepared for the return of the tonic" and "helps to neutralize the temporary key"
    /// (Aldwell, Schachter and Cadwallader 2019, p. 252). The dominant and goal that were the sign are then heard as an
    /// applied chord and its goal, which are no "real change of key" (p. 246).
    pub fn for_opening_tonic(settled: &[Key], opened: Key, at: (&[Slice], usize)) -> Option<KeysLeft> {
        let is_dominant =
            |chord: Chord| lead_of(chord, chord.root, 0b1111).is_some_and(|lead| lead.goal == opened.tonic);
        let is_left =
            |key: &Key| key.tonic != opened.tonic && chords_of_one_key((opened, *key), at).any(is_dominant);
        let keys: KeySet = settled.iter().copied().filter(is_left).collect();
        (!keys.is_empty()).then_some(KeysLeft { keys, to: opened, why: Left::OpeningTonic })
    }

    pub fn keys(&self) -> KeySet {
        self.keys
    }

    /// The key in which the music goes on.
    pub fn to(&self) -> Key {
        self.to
    }

    pub fn why(&self) -> Left {
        self.why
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

    /// Whether G, the key of a first sign, is given up for C, whose tonic opened the music, with the notes named sounding.
    fn returns_to_c(notes: &[(&str, i32)]) -> bool {
        KeysLeft::for_opening_tonic(&[major("G"), major("C")], major("C"), (&[slice_of(0.0, notes)], 0))
            .is_some()
    }

    #[test]
    fn a_dominant_of_the_opening_key_with_its_own_fourth_degree_gives_up_the_key_of_the_first_sign() {
        assert!(returns_to_c(&[("G", 43), ("B", 59), ("D", 62), ("F", 65)]));
    }

    #[test]
    fn another_chord_that_only_the_opening_key_has_gives_up_nothing() {
        assert!(!returns_to_c(&[("F", 41), ("A", 57), ("C", 60)]));
    }

    #[test]
    fn a_chord_that_the_new_key_lacks_stays_in_the_key_held() {
        assert!(is(stays_in, &[("G", 43), ("B", 59), ("D", 62), ("F", 65)]));
    }
}
