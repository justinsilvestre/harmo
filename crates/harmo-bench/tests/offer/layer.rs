use harmo::offers::layer::LayerOffers;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::offer::layer::*;

fn label(key: &str, root: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    Label::new(Key::parse(key, "major").unwrap(), None, chord, chord.root)
}

#[test]
fn a_chord_is_the_same_reading_in_another_key() {
    assert!(OfferLayer::Chord.same_reading()(&label("C", "G"), &label("G", "G")));
}

#[test]
fn a_whole_reading_differs_in_another_key() {
    assert!(!OfferLayer::Joint.same_reading()(&label("C", "G"), &label("G", "G")));
}

#[test]
fn a_key_reading_matches_any_chord_in_that_key() {
    assert!(OfferLayer::Key.reading_of(&label("C", "G")).matches(&label("C", "F")));
}

#[test]
fn a_key_is_looked_for_among_the_keys_offered_by_layer() {
    let by_layer = LayerOffers { keys: vec![label("G", "D").key], ..LayerOffers::default() };
    assert!(OfferLayer::Key.is_offered((&[], &by_layer), &label("G", "G")));
}
