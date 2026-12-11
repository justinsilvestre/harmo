use harmo::pitch::tpc_from_name;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::pivot::*;

fn chord(root: &str, quality: Quality) -> Chord {
    Chord::new(tpc_from_name(root).unwrap(), quality)
}

fn key(tonic: &str, mode: &str) -> Key {
    Key::parse(tonic, mode).unwrap()
}

#[test]
fn the_tonic_of_the_first_key_is_a_pivot_to_its_dominant() {
    assert!(can_pivot(chord("C", Quality::Major), key("C", "major"), key("G", "major")));
}

#[test]
fn a_chord_with_the_new_keys_leading_tone_is_not_a_pivot() {
    assert!(!can_pivot(chord("D", Quality::Major), key("C", "major"), key("G", "major")));
}

#[test]
fn the_supertonic_of_b_flat_is_a_pivot_to_c_minor() {
    assert!(can_pivot(chord("C", Quality::Minor), key("B-", "major"), key("C", "minor")));
}

#[test]
fn a_chord_is_no_pivot_between_a_key_and_itself() {
    assert!(!can_pivot(chord("C", Quality::Major), key("C", "major"), key("C", "major")));
}

#[test]
fn the_dominant_is_no_pivot_between_parallel_keys() {
    assert!(!can_pivot(chord("G", Quality::Major), key("C", "minor"), key("C", "major")));
}

#[test]
fn a_seventh_chord_needs_its_seventh_in_both_keys() {
    assert!(!can_pivot(chord("C", Quality::MajorSeventh), key("C", "major"), key("F", "major")));
}
