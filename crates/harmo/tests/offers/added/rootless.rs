use harmo::engine::test_layers::slice_of;
use harmo::offers::added::rootless::*;
use harmo::offers::layer::ChordName;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::label::Label;

/// A chord in C major over the bass named.
fn in_c(root: &str, quality: Quality, bass: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(Key::parse("C", "major").unwrap(), None, chord, tpc_from_name(bass).unwrap())
}

fn chord(root: &str, quality: Quality, inversion: u8) -> ChordName {
    ChordName { root: tpc_from_name(root).unwrap(), quality, inversion }
}

#[test]
fn offers_the_leading_tone_triad_beside_a_rootless_dominant_seventh() {
    let slice = slice_of(0.0, &[("D", 50), ("F", 53), ("B", 59)]);
    let spelling = rootless_spelling(&in_c("G", Quality::DominantSeventh, "D"), &slice);
    assert_eq!(spelling, Some(chord("B", Quality::Diminished, 1)));
}

#[test]
fn offers_the_dominant_seventh_beside_a_leading_tone_triad() {
    let slice = slice_of(0.0, &[("D", 50), ("F", 53), ("B", 59)]);
    let spelling = rootless_spelling(&in_c("B", Quality::Diminished, "D"), &slice);
    assert_eq!(spelling, Some(chord("G", Quality::DominantSeventh, 2)));
}

#[test]
fn offers_nothing_where_the_dominant_root_sounds() {
    let slice = slice_of(0.0, &[("D", 50), ("G", 55), ("F", 65), ("B", 59)]);
    assert_eq!(rootless_spelling(&in_c("G", Quality::DominantSeventh, "D"), &slice), None);
}

#[test]
fn offers_nothing_beside_a_diminished_triad_on_another_degree() {
    let slice = slice_of(0.0, &[("D", 50), ("F", 53), ("Ab", 56)]);
    let (minor, d) = (Key::parse("C", "minor").unwrap(), tpc_from_name("D").unwrap());
    let supertonic = Label::new(minor, None, Chord::new(d, Quality::Diminished), d);
    assert_eq!(rootless_spelling(&supertonic, &slice), None);
}
