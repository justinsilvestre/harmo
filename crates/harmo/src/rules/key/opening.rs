//! The key at the opening, on trial in the search.
//!
//! Before any key is held, a listener holds the keys whose scale holds the notes heard so far, one unsettled
//! reading. This is the elimination model of Longuet-Higgins and Steedman as Temperley describes it, which
//! "eliminates all keys whose scales do not contain that pitch" and, where a step would eliminate every key,
//! undoes it (Temperley 2001, p. 169). A minor key's scale has both forms of its sixth and seventh degrees.
//! Temperley objects that a chromatic note does not eliminate a key in perception (p. 169). That holds of a key already
//! held, and at the opening of the key whose tonic the music opens on (`opens_on_tonic`).

use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};

/// Reports whether the key's scale holds every note sounding in the slice.
pub fn holds_notes(key: Key, slice: &Slice) -> bool {
    slice.notes.iter().all(|note| key.is_scale_tone(note.tpc))
}

/// Reports whether the notes heard up to slice `last` leave the key possible at the opening: no slice up to it
/// rules the key out (`rules_out_at`).
pub fn holds_notes_so_far(key: Key, slices: &[Slice], last: usize) -> bool {
    slices.iter().take(last + 1).all(|slice| holds_notes(key, slice))
}

/// Reports whether the notes heard at slice `index` rule the key out at the opening: a note outside its scale
/// sounds there.
pub fn rules_out_at(key: Key, slices: &[Slice], index: usize) -> bool {
    note_outside(key, slices, index).is_some()
}

/// Returns the place among the notes of slice `index` of the first that lies outside the key's scale, if one does.
pub fn note_outside(key: Key, slices: &[Slice], index: usize) -> Option<u32> {
    slices[index].notes.iter().position(|note| !key.is_scale_tone(note.tpc)).map(|place| place as u32)
}

/// Reports whether the music opens on the key's tonic: the first notes heard state its tonic triad over its root, with its
/// third. "With only a few exceptions, a tonal work starts with tonic of the home key" (Caplin 2024, p. 7), and such an
/// "opening tonic" establishes "the tonality", "serving as a point of departure" (Aldwell, Schachter and Cadwallader 2019,
/// p. 119). A listener who has heard one holds a key implied by more than its scale, which a chromatic note does "not
/// prevent" (Temperley 2001, p. 169), so the scale test does not rule it out: it stays an opening reading until a sign
/// settles the opening.
pub fn opens_on_tonic(key: Key, slices: &[Slice]) -> bool {
    let quality = match key.mode {
        Mode::Major => Quality::Major,
        Mode::Minor => Quality::Minor,
    };
    let tonic = Chord::new(key.tonic, quality);
    let sounds_third = |slice: &Slice| slice.notes.iter().any(|note| tonic.member_index(note.tpc) == Some(1));
    let first = slices.iter().find(|slice| !slice.notes.is_empty());
    first.is_some_and(|slice| states_tonic(tonic, slice, true) && sounds_third(slice))
}

/// Reports whether the notes sounding in the slice state the tonic triad `chord`, so that a sign heard there is heard
/// in the notes and not only in one history's reading of them (docs/design/listener-state.md, "The key at the
/// opening"): the lowest note is a member of the triad, and for a cadence its root, since a cadence's final tonic
/// "appears as a consonant triad in root position", a requirement that "must completely obtain" (Caplin 2024,
/// p. 62), and harmonies over a pedal have their bass notes "replaced by the pedal" (Caplin 2024, list of symbols);
/// no other major or minor triad sounds whole among the notes; and a major triad does not sound with its minor
/// seventh, which makes it a dominant seventh, as I7 is V7/IV (Kostka, Payne and Almén 2023, p. 256). Other notes
/// outside the triad, such as a suspension or an appoggiatura over it (pp. 198, 211), leave it stated.
pub fn states_tonic(chord: Chord, slice: &Slice, root_position: bool) -> bool {
    let sounds = |tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let is_member = |tpc| chord.members().any(|member| member == tpc);
    let Some(lowest) = slice.bass().map(|note| note.tpc) else { return false };
    let in_bass = if root_position { lowest == chord.root } else { is_member(lowest) };
    let with_seventh = chord.quality == Quality::Major && sounds(chord.root - 2);
    let triads = [Quality::Major.template(), Quality::Minor.template()];
    let states_other =
        |root: i32| root != chord.root && triads.iter().any(|t| t.iter().all(|&i| sounds(root + i)));
    in_bass && !with_seventh && !slice.notes.iter().any(|note| states_other(note.tpc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_layers::slice_of;
    use crate::pitch::tpc_from_name;

    /// Reports whether the notes named, after a rest, open on the tonic of the key.
    fn opens_on(tonic: &str, mode: Mode, notes: &[(&str, i32)]) -> bool {
        let key = Key::new(tpc_from_name(tonic).unwrap(), mode);
        opens_on_tonic(key, &[slice_of(0.0, &[]), slice_of(1.0, notes), slice_of(2.0, &[("F", 65)])])
    }

    #[test]
    fn a_tonic_triad_in_root_position_opens_its_key() {
        // Bach, chorale 329, pickup.
        assert!(opens_on("G", Mode::Major, &[("G", 55), ("B", 62), ("D", 67)]));
    }

    #[test]
    fn a_first_chord_opens_no_key_of_which_it_is_the_dominant() {
        assert!(!opens_on("C", Mode::Major, &[("G", 55), ("B", 62), ("D", 67)]));
    }

    #[test]
    fn a_first_chord_over_its_third_opens_no_key() {
        assert!(!opens_on("G", Mode::Major, &[("B", 47), ("D", 62), ("G", 67)]));
    }

    #[test]
    fn a_first_chord_without_its_third_opens_no_key() {
        assert!(!opens_on("G", Mode::Major, &[("G", 55), ("D", 62)]));
    }

    fn triad(root: &str, quality: Quality) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), quality)
    }

    #[test]
    fn a_major_triad_over_another_bass_states_no_tonic() {
        // Monteverdi, madrigal 4/11, m. 2.1: A-C-E struck over the A of the first bar.
        let slice = slice_of(0.0, &[("A", 57), ("C", 72), ("E", 76)]);
        assert!(!states_tonic(triad("C", Quality::Major), &slice, false));
    }

    #[test]
    fn a_triad_beside_a_whole_other_triad_states_no_tonic() {
        // Reger, modulation 19, m. 1.2: F-Ab-Db is D-flat major, not F minor.
        let slice = slice_of(0.0, &[("F", 53), ("Ab", 56), ("F", 65), ("Db", 73)]);
        assert!(!states_tonic(triad("F", Quality::Minor), &slice, false));
    }

    #[test]
    fn a_major_triad_with_its_minor_seventh_states_no_tonic() {
        let slice = slice_of(0.0, &[("F", 53), ("A", 57), ("C", 60), ("Eb", 63)]);
        assert!(!states_tonic(triad("F", Quality::Major), &slice, false));
    }

    #[test]
    fn a_suspension_over_a_tonic_in_root_position_leaves_it_stated() {
        let slice = slice_of(0.0, &[("C", 48), ("G", 55), ("C", 60), ("F", 65)]);
        assert!(states_tonic(triad("C", Quality::Major), &slice, true));
    }

    #[test]
    fn a_cadence_tonic_over_its_fifth_is_not_in_root_position() {
        let slice = slice_of(0.0, &[("G", 43), ("C", 60), ("Eb", 63)]);
        assert!(!states_tonic(triad("C", Quality::Minor), &slice, true));
    }
}
