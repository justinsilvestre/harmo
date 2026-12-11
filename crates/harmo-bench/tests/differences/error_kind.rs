use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::chord_relation::{QualityChange, RootInterval};
use harmo_bench::differences::error_kind::*;

fn label(key: &str, root: &str, quality: Quality, bass: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(Key::parse(key, "major").unwrap(), None, chord, tpc_from_name(bass).unwrap())
}

fn dominant(bass: &str) -> Label {
    label("C", "G", Quality::Major, bass)
}

#[test]
fn different_key_is_a_key_error() {
    let kind = classify_difference(&dominant("G"), &label("G", "G", Quality::Major, "G"), true);
    assert_eq!(kind.name(), "key: dominant, sustained");
}

#[test]
fn leading_tone_chord_for_dominant_is_a_root_a_third_away() {
    let kind = classify_difference(&dominant("G"), &label("C", "B", Quality::Diminished, "B"), false);
    assert_eq!(kind, ErrorKind::Root(RootInterval::Third));
}

#[test]
fn added_seventh_is_a_quality_error() {
    let kind = classify_difference(&dominant("G"), &label("C", "G", Quality::DominantSeventh, "G"), false);
    assert_eq!(kind, ErrorKind::Quality(QualityChange::ExtraSeventh));
}

#[test]
fn different_bass_alone_is_an_inversion_error() {
    assert_eq!(classify_difference(&dominant("G"), &dominant("B"), false), ErrorKind::Inversion);
}

#[test]
fn applied_reading_of_a_diatonic_chord_is_a_function_error() {
    let c = Key::parse("C", "major").unwrap();
    let chord = Chord::new(tpc_from_name("E").unwrap(), Quality::Major);
    let applied = Label::new(c, Key::parse("A", "minor"), chord, chord.root);
    let mixture = Label::new(c, None, chord, chord.root);
    assert_eq!(classify_difference(&applied, &mixture, false), ErrorKind::Function);
}
