use harmo::offers::offer::related_keys::*;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;

/// The major triad on `root` in root position, in `key` of `mode`, tonicizing `tonicized` if given.
fn triad(key: (&str, &str), tonicized: Option<&str>, root: &str) -> Label {
    let key = Key::parse(key.0, key.1).unwrap();
    let tonicized = tonicized.map(|tonic| Key::parse(tonic, "major").unwrap());
    let root = tpc_from_name(root).unwrap();
    Label::new(key, tonicized, Chord::new(root, Quality::Major), root)
}

#[test]
fn a_key_left_just_before_the_moment_is_held_near_it() {
    assert!(is_held(0.0..3.0, 10.0, KeyHeld::Near));
}

#[test]
fn a_key_left_just_before_the_moment_is_not_held_since() {
    assert!(!is_held(0.0..3.0, 10.0, KeyHeld::Since));
}

#[test]
fn a_key_reached_after_the_moment_is_held_since() {
    assert!(is_held(12.0..14.0, 10.0, KeyHeld::Since));
}

#[test]
fn a_dominant_in_the_key_the_first_reading_tonicizes_is_admitted() {
    let (first, alternative) = (triad(("C", "major"), Some("F"), "C"), triad(("F", "major"), None, "C"));
    assert!(RelatedKeyOffers::Tonicization.admits(&alternative, &first));
}

#[test]
fn the_tonic_read_in_the_relative_minor_is_not_a_tonicization() {
    let (first, alternative) = (triad(("C", "major"), None, "C"), triad(("A", "minor"), None, "C"));
    assert!(!RelatedKeyOffers::Tonicization.admits(&alternative, &first));
}
