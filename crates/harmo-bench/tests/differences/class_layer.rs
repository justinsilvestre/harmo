use harmo::engine::model::Function;
use harmo::engine::model::Reading;
use harmo::offers::layer::{ChordName, LayerOffers};
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::disagreement_class::DisagreementClass;
use harmo_bench::offer::layer::OfferLayer;

fn label(key: &str, root: &str, bass: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    Label::new(Key::parse(key, "major").unwrap(), None, chord, tpc_from_name(bass).unwrap())
}

fn offers(keys: &[&str], chords: &[Label]) -> LayerOffers {
    let keys = keys.iter().map(|k| Key::parse(k, "major").unwrap()).collect();
    LayerOffers { keys, chords: chords.iter().map(ChordName::of).collect(), numerals: vec![] }
}

#[test]
fn a_key_difference_is_judged_on_keys() {
    assert_eq!(DisagreementClass::DifferentKeySameChord.layer(), OfferLayer::Key);
}

#[test]
fn a_seventh_against_a_triad_is_judged_on_chords() {
    assert_eq!(DisagreementClass::SeventhVsTriad.layer(), OfferLayer::Chord);
}

#[test]
fn a_cadential_six_four_is_judged_on_whole_readings() {
    assert_eq!(DisagreementClass::CadentialSixFour.layer(), OfferLayer::Joint);
}

#[test]
fn an_applied_chord_against_a_diatonic_one_is_judged_on_whole_readings() {
    assert_eq!(DisagreementClass::AppliedVsDiatonic.layer(), OfferLayer::Joint);
}

#[test]
fn a_key_offered_by_layer_is_offered_whatever_chord_it_holds() {
    let by_layer = offers(&["F"], &[]);
    assert!(OfferLayer::Key.is_offered((&[], &by_layer), &label("F", "C", "C")));
}

#[test]
fn a_chord_offered_by_layer_is_offered_in_any_key() {
    let by_layer = offers(&[], &[label("C", "G", "G")]);
    assert!(OfferLayer::Chord.is_offered((&[], &by_layer), &label("G", "G", "G")));
}

#[test]
fn a_chord_over_another_bass_is_not_offered_by_layer() {
    let by_layer = offers(&[], &[label("C", "G", "G")]);
    assert!(!OfferLayer::Chord.is_offered((&[], &by_layer), &label("C", "G", "B")));
}

#[test]
fn a_whole_reading_must_be_in_the_joint_list() {
    let by_layer = offers(&["C"], &[label("C", "G", "G")]);
    assert!(!OfferLayer::Joint.is_offered((&[], &by_layer), &label("C", "G", "G")));
}

#[test]
fn a_proposed_reading_matches_a_chord_whatever_its_inversion() {
    let key = Key::parse("C", "major").unwrap();
    let reading = Reading {
        chord: Chord::new(tpc_from_name("G").unwrap(), Quality::Major),
        function: Function::diatonic(key),
    };
    assert!(OfferLayer::Chord.is_proposal_of(&label("D", "G", "B"), &reading));
}
