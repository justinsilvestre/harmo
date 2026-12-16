//! The authentic cadence that ends a cadential progression, as the notes give it, in the search that holds a
//! listener state (docs/design/listener-state.md, "The arrival, and what it does to the expected cadence").
//!
//! "It is thus the role of a cadential progression to confirm a tonal center as such", and it does so "by
//! introducing dominant harmony in its most stable form—in root position" (Caplin 2024, p. 23). What tells a
//! cadential progression from a root-position dominant that prolongs the tonic around it, the progression I–V–I
//! that may be either (p. 24), is the music before the dominant that announces "a cadence is forthcoming" (p. 31):
//! the pre-dominant, "usually built over the fourth scale degree in the bass", which with the initial tonic "provides
//! a powerful melodic ascent in the bass toward the fifth degree" (p. 23). The pre-dominants include II6 and IV,
//! "applied (or secondary) dominants to the dominant built over the raised fourth degree", the augmented sixths and
//! the Neapolitan (p. 23, note 72), and II in root position, "a regular element" of the cadence that ends in the
//! dominant's key (p. 123); the cadential six-four embellishes the dominant after it (Kostka, Payne and Almén
//! 2023, p. 135).
//!
//! The cadence is read from the notes, so that every listener hears it alike, as the signs of a key are: the bass,
//! the lowest note sounding, moves to the fifth degree from the fourth, the raised fourth, the lowered sixth or the
//! second, or the tonic's root and third sound over the fifth degree as a six-four before the leading tone; the
//! leading tone then sounds over that bass; and the tonic arrives in the bass on a strong beat, its triad stated.

use crate::pitch::Tpc;
use crate::rules::chord::contradiction::states_no_chord;
use crate::score::slicing::Slice;
use crate::theory::key::{Key, Mode};

/// The weakest metric level at which a cadence's tonic arrives, as `rules::key::sign` takes it.
const STRONG_BEAT: u8 = 3;

/// Returns the key of the authentic cadence whose tonic arrives at slice `at`, where a cadential progression leads
/// to it as the notes give it.
pub fn cadence_heard(slices: &[Slice], at: usize) -> Option<Key> {
    let key = tonic_arrival(slices, at)?;
    let dominant = slices[..at].iter().rev().take_while(|slice| has_bass(slice, key.tonic + 1)).count();
    let span = &slices[at - dominant..at];
    let leading_tone = span.iter().position(|slice| sounds(slice, key.tonic + 5))?;
    let six_four =
        span[..leading_tone].iter().any(|slice| sounds(slice, key.tonic) && sounds(slice, third(key)));
    let pre_dominants = [key.tonic - 1, key.tonic + 6, key.tonic - 4, key.tonic + 2];
    let before = slices[..at - dominant].last().and_then(|slice| slice.bass());
    let approached = before.is_some_and(|bass| pre_dominants.contains(&bass.tpc));
    (six_four || approached).then_some(key)
}

/// Returns the key whose tonic arrives at slice `at`: struck in the bass on a strong beat, with its third and
/// without the minor seventh above it, where the notes state a chord.
fn tonic_arrival(slices: &[Slice], at: usize) -> Option<Key> {
    let slice = slices.get(at)?;
    let bass = slice.bass().filter(|bass| bass.attacked)?;
    let mode = match (sounds(slice, bass.tpc + 4), sounds(slice, bass.tpc - 3)) {
        (true, false) => Mode::Major,
        (false, true) => Mode::Minor,
        _ => return None,
    };
    let arrives = slice.metric_level >= STRONG_BEAT && !sounds(slice, bass.tpc - 2);
    (arrives && !states_no_chord(slices, at)).then_some(Key::new(bass.tpc, mode))
}

fn third(key: Key) -> Tpc {
    match key.mode {
        Mode::Major => key.tonic + 4,
        Mode::Minor => key.tonic - 3,
    }
}

fn has_bass(slice: &Slice, tpc: Tpc) -> bool {
    slice.bass().is_some_and(|bass| bass.tpc == tpc)
}

fn sounds(slice: &Slice, tpc: Tpc) -> bool {
    slice.notes.iter().any(|note| note.tpc == tpc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_layers::{i_v_i, slice_of};

    const TONIC: [(&str, i32); 3] = [("C", 48), ("E", 64), ("G", 67)];
    const DOMINANT: [(&str, i32); 3] = [("G", 43), ("B", 62), ("D", 67)];

    fn heard(before: &[(&str, i32)], tonic: &[(&str, i32)]) -> Option<Key> {
        let slices = [slice_of(0.0, before), slice_of(1.0, &DOMINANT), slice_of(2.0, tonic)];
        cadence_heard(&slices, 2)
    }

    #[test]
    fn a_pre_dominant_over_the_fourth_degree_makes_the_dominant_and_tonic_a_cadence() {
        let ii6 = [("F", 41), ("A", 57), ("D", 62)];
        assert_eq!(heard(&ii6, &TONIC), Some(Key::new(0, Mode::Major)));
    }

    #[test]
    fn a_cadential_six_four_makes_the_dominant_and_tonic_a_cadence() {
        let slices = [
            slice_of(0.0, &[("G", 43), ("C", 60), ("E", 64)]),
            slice_of(1.0, &DOMINANT),
            slice_of(2.0, &TONIC),
        ];
        assert_eq!(cadence_heard(&slices, 2), Some(Key::new(0, Mode::Major)));
    }

    #[test]
    fn a_root_position_tonic_before_the_dominant_makes_no_cadence() {
        assert_eq!(cadence_heard(&i_v_i(), 2), None);
    }

    #[test]
    fn a_tonic_with_its_minor_seventh_is_no_arrival() {
        let iv = [("F", 41), ("A", 57), ("C", 60)];
        assert_eq!(heard(&iv, &[("C", 48), ("E", 64), ("G", 67), ("Bb", 70)]), None);
    }
}
