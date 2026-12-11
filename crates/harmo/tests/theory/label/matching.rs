use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo::theory::label::matching::*;

fn label(key: &str, root: &str, bass: &str) -> Label {
    let key = Key::parse(key, "major").unwrap();
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    Label::new(key, None, chord, tpc_from_name(bass).unwrap())
}

#[test]
fn the_same_label_matches_exactly() {
    assert!(is_exact_match(&label("C", "G", "G"), &label("C", "G", "G")));
}

#[test]
fn an_exact_match_requires_the_key() {
    assert!(!is_exact_match(&label("G", "G", "G"), &label("C", "G", "G")));
}

#[test]
fn an_exact_match_requires_the_inversion() {
    assert!(!is_exact_match(&label("C", "G", "B"), &label("C", "G", "G")));
}
