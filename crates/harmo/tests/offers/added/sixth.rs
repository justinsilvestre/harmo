use harmo::engine::test_layers::slice_of;
use harmo::offers::added::sixth::*;
use harmo::offers::layer::ChordName;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::label::Label;

const C_MAJOR: (&str, &str) = ("C", "major");
const G_MINOR: (&str, &str) = ("G", "minor");

/// A chord in the key named over the bass named.
fn reading(key: (&str, &str), (root, quality): (&str, Quality), bass: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(Key::parse(key.0, key.1).unwrap(), None, chord, tpc_from_name(bass).unwrap())
}

fn chord(root: &str, quality: Quality, inversion: u8) -> ChordName {
    ChordName { root: tpc_from_name(root).unwrap(), quality, inversion }
}

#[test]
fn offers_the_supertonic_sixth_beside_the_subdominant_in_major() {
    let slice = slice_of(0.0, &[("F", 53), ("A", 57), ("D", 62)]);
    let sixth = subdominant_sixth(&reading(C_MAJOR, ("F", Quality::Major), "F"), &slice);
    assert_eq!(sixth, Some(chord("D", Quality::Minor, 1)));
}

#[test]
fn offers_the_diminished_supertonic_sixth_beside_the_minor_subdominant() {
    let slice = slice_of(0.0, &[("C", 48), ("Eb", 51), ("A", 57)]);
    let sixth = subdominant_sixth(&reading(G_MINOR, ("C", Quality::Minor), "C"), &slice);
    assert_eq!(sixth, Some(chord("A", Quality::Diminished, 1)));
}

#[test]
fn offers_the_neapolitan_sixth_beside_the_minor_subdominant() {
    let slice = slice_of(0.0, &[("C", 48), ("Eb", 51), ("Ab", 56)]);
    let sixth = subdominant_sixth(&reading(G_MINOR, ("C", Quality::Minor), "C"), &slice);
    assert_eq!(sixth, Some(chord("Ab", Quality::Major, 1)));
}

#[test]
fn offers_nothing_where_the_fifth_sounds() {
    let slice = slice_of(0.0, &[("F", 53), ("A", 57), ("C", 60), ("D", 62)]);
    assert_eq!(subdominant_sixth(&reading(C_MAJOR, ("F", Quality::Major), "F"), &slice), None);
}

#[test]
fn offers_nothing_where_the_subdominant_bass_is_not_the_lowest_note() {
    let slice = slice_of(0.0, &[("D", 50), ("F", 53), ("A", 57)]);
    assert_eq!(subdominant_sixth(&reading(C_MAJOR, ("F", Quality::Major), "F"), &slice), None);
}

#[test]
fn offers_nothing_beside_another_degree() {
    let slice = slice_of(0.0, &[("C", 48), ("E", 52), ("A", 57)]);
    assert_eq!(subdominant_sixth(&reading(C_MAJOR, ("C", Quality::Major), "C"), &slice), None);
}

#[test]
fn offers_nothing_beside_the_subdominant_in_inversion() {
    let slice = slice_of(0.0, &[("A", 45), ("F", 53), ("D", 62)]);
    assert_eq!(subdominant_sixth(&reading(C_MAJOR, ("F", Quality::Major), "A"), &slice), None);
}
