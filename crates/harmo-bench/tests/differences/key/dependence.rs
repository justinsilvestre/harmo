use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::key::dependence::*;

fn label(key: &str, root: &str) -> Option<Label> {
    let root = tpc_from_name(root).unwrap();
    Some(Label::new(Key::parse(key, "major").unwrap(), None, Chord::new(root, Quality::Major), root))
}

fn sample() -> KeyDependence {
    let expert = [label("C", "C"), label("C", "G"), label("C", "F"), label("C", "C"), None];
    let engine = [label("C", "C"), label("C", "D"), label("G", "F"), label("G", "D"), label("C", "C")];
    tally_key_dependence(&expert, &engine)
}

#[test]
fn counts_chord_matches_where_the_key_is_right() {
    let right = sample().key_right;
    assert_eq!((right.frames, right.chord), (2, 1));
}

#[test]
fn counts_chord_matches_where_the_key_is_wrong() {
    let wrong = sample().key_wrong;
    assert_eq!((wrong.frames, wrong.chord), (2, 1));
}

#[test]
fn shares_chord_errors_by_key() {
    assert_eq!(sample().chord_wrong_key_right_share(), 0.5);
}

#[test]
fn share_is_zero_without_chord_errors() {
    assert_eq!(KeyDependence::default().chord_wrong_key_right_share(), 0.0);
}
