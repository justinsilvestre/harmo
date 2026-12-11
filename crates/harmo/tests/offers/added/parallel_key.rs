use harmo::engine::test_layers::slice_of;
use harmo::offers::added::parallel_key::*;
use harmo::theory::key::Key;

fn key(tonic: &str, mode: &str) -> Key {
    Key::parse(tonic, mode).unwrap()
}

#[test]
fn a_lowered_third_marks_the_minor_mode_in_a_major_key() {
    let slices = [slice_of(0.0, &[("C", 48), ("E-", 51), ("G", 55)])];
    assert!(sounds_minor_mode(&slices, key("C", "major")));
}

#[test]
fn a_lowered_sixth_marks_the_minor_mode_in_a_major_key() {
    let slices = [slice_of(0.0, &[("F", 53), ("A-", 56), ("C", 60)])];
    assert!(sounds_minor_mode(&slices, key("C", "major")));
}

#[test]
fn a_respelled_third_does_not_mark_the_minor_mode() {
    let slices = [slice_of(0.0, &[("D#", 51), ("E", 52)])];
    assert!(!sounds_minor_mode(&slices, key("C", "major")));
}
