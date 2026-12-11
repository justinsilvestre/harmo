use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::disagreement_class::*;

fn label(key: &str, root: &str, quality: Quality, bass: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(Key::parse(key, "major").unwrap(), None, chord, tpc_from_name(bass).unwrap())
}

fn classify(a: Label, b: Label) -> DisagreementClass {
    classify_disagreement(&a, &b)
}

#[test]
fn tonic_six_four_against_dominant_is_cadential() {
    let class = classify(label("C", "C", Quality::Major, "G"), label("C", "G", Quality::Major, "G"));
    assert_eq!(class, DisagreementClass::CadentialSixFour);
}

#[test]
fn applied_dominant_against_dominant_of_new_key_is_tonicization() {
    let c = Key::parse("C", "major").unwrap();
    let chord = Chord::new(tpc_from_name("D").unwrap(), Quality::Major);
    let applied = Label::new(c, Key::parse("G", "major"), chord, chord.root);
    let class = classify(applied, label("G", "D", Quality::Major, "D"));
    assert_eq!(class, DisagreementClass::TonicizationVsModulation);
}

#[test]
fn same_chord_in_different_keys_is_a_key_difference() {
    let class = classify(label("C", "F", Quality::Major, "F"), label("F", "F", Quality::Major, "F"));
    assert_eq!(class, DisagreementClass::DifferentKeySameChord);
}

#[test]
fn dominant_seventh_against_dominant_triad_is_seventh_vs_triad() {
    let class =
        classify(label("C", "G", Quality::DominantSeventh, "G"), label("C", "G", Quality::Major, "G"));
    assert_eq!(class, DisagreementClass::SeventhVsTriad);
}

#[test]
fn same_chord_over_another_bass_is_an_inversion_difference() {
    let class = classify(label("C", "F", Quality::Major, "A"), label("C", "F", Quality::Major, "F"));
    assert_eq!(class, DisagreementClass::Inversion);
}

#[test]
fn dominant_against_leading_tone_chord_is_roots_a_third_apart() {
    let class = classify(label("C", "G", Quality::Major, "G"), label("C", "B", Quality::Diminished, "B"));
    assert_eq!(class, DisagreementClass::RootAThirdApart);
}

#[test]
fn subdominant_against_dominant_is_other() {
    let class = classify(label("C", "F", Quality::Major, "F"), label("C", "G", Quality::Major, "G"));
    assert_eq!(class, DisagreementClass::Other);
}
