use harmo::engine::test_layers::slice_of;
use harmo::offers::added::triad::*;
use harmo::offers::layer::ChordName;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;

/// A chord in C major over the bass named.
fn in_c(root: &str, quality: Quality, bass: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(Key::parse("C", "major").unwrap(), None, chord, tpc_from_name(bass).unwrap())
}

#[test]
fn offers_the_triad_where_the_seventh_is_silent() {
    let slice = slice_of(0.0, &[("B", 47), ("D", 50), ("G", 55)]);
    let triad = triad_without_seventh(&in_c("G", Quality::DominantSeventh, "B"), &slice);
    let expected = ChordName { root: tpc_from_name("G").unwrap(), quality: Quality::Major, inversion: 1 };
    assert_eq!(triad, Some(expected));
}

#[test]
fn offers_nothing_where_the_seventh_sounds() {
    let slice = slice_of(0.0, &[("B", 47), ("F", 53), ("G", 55)]);
    assert_eq!(triad_without_seventh(&in_c("G", Quality::DominantSeventh, "B"), &slice), None);
}

#[test]
fn offers_nothing_where_the_seventh_is_the_bass() {
    let slice = slice_of(0.0, &[("B", 47), ("D", 50), ("G", 55)]);
    assert_eq!(triad_without_seventh(&in_c("G", Quality::DominantSeventh, "F"), &slice), None);
}

#[test]
fn offers_nothing_beside_a_triad() {
    let slice = slice_of(0.0, &[("C", 48), ("E", 52), ("G", 55)]);
    assert_eq!(triad_without_seventh(&in_c("C", Quality::Major, "C"), &slice), None);
}
