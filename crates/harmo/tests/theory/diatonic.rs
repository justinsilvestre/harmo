use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::diatonic::*;
use harmo::theory::key::Key;

fn chord(root: &str, quality: Quality) -> Chord {
    Chord::new(tpc_from_name(root).unwrap(), quality)
}

fn key(tonic: &str, mode: &str) -> Key {
    Key::parse(tonic, mode).unwrap()
}

#[test]
fn a_chord_of_the_melodic_minor_scale_is_diatonic_in_minor() {
    assert!(is_diatonic(chord("D", Quality::Major), key("A", "minor")));
}

#[test]
fn the_subdominant_seventh_with_the_raised_sixth_is_diatonic_in_minor() {
    assert!(is_diatonic(chord("E", Quality::DominantSeventh), key("B", "minor")));
}

#[test]
fn the_major_tonic_is_not_diatonic_in_minor() {
    assert!(!is_diatonic(chord("A", Quality::Major), key("A", "minor")));
}

#[test]
fn the_lowered_sixth_is_not_diatonic_in_major() {
    assert!(!is_diatonic(chord("F", Quality::Minor), key("C", "major")));
}
