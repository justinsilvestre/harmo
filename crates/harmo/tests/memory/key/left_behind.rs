use harmo::engine::test_layers::slice_of;
use harmo::memory::key::left_behind::{Established, KeysBehind};
use harmo::theory::key::{Key, Mode};

const D_MAJOR: Key = Key { tonic: 2, mode: Mode::Major };
const D_MINOR: Key = Key { tonic: 2, mode: Mode::Minor };
const F: Key = Key { tonic: -1, mode: Mode::Major };

/// What the listener remembers after a key is held established, a cadence arrives in another, and the chords given follow,
/// each from its lowest note up.
fn after(held: Key, cadence: Key, chords: &[&[&str]]) -> KeysBehind {
    let hears = |behind: KeysBehind, names: &[&str], cadence| {
        let notes: Vec<(&str, i32)> = names.iter().copied().zip(48..).collect();
        let keys = [held].into_iter().collect();
        behind.after(&slice_of(0.0, &notes), &Established { keys, cadence })
    };
    let arrived = hears(KeysBehind::default(), &["C"], Some(cadence));
    chords.iter().fold(arrived, |behind, names| hears(behind, names, None))
}

const C7: &[&str] = &["C", "E", "G", "Bb"];
const F_MAJOR: &[&str] = &["F", "A", "C"];
const A7: &[&str] = &["A", "C#", "E", "G"];

#[test]
fn a_cadence_alone_leaves_no_key_behind() {
    assert!(!after(D_MINOR, F, &[]).has_left(D_MINOR));
}

#[test]
fn the_new_dominant_without_its_tonic_leaves_no_key_behind() {
    assert!(!after(D_MINOR, F, &[C7]).has_left(D_MINOR));
}

#[test]
fn a_key_is_left_behind_once_the_new_dominant_leads_to_its_tonic_again() {
    assert!(after(D_MINOR, F, &[C7, F_MAJOR]).has_left(D_MINOR));
}

#[test]
fn another_chord_between_the_new_dominant_and_its_tonic_leaves_no_key_behind() {
    assert!(!after(D_MINOR, F, &[C7, &["D", "F", "A"], F_MAJOR]).has_left(D_MINOR));
}

#[test]
fn its_augmented_sixth_shows_a_key_again() {
    assert!(!after(D_MINOR, F, &[C7, F_MAJOR, &["Bb", "D", "G#"]]).has_left(D_MINOR));
}

#[test]
fn its_dominant_triad_shows_a_minor_key_again_by_its_leading_tone() {
    assert!(!after(D_MINOR, F, &[C7, F_MAJOR, &["A", "C#", "E"]]).has_left(D_MINOR));
}

#[test]
fn its_dominant_seventh_shows_a_key_again() {
    assert!(!after(D_MINOR, F, &[C7, F_MAJOR, A7]).has_left(D_MINOR));
}

#[test]
fn a_common_chord_does_not_show_a_key_again() {
    assert!(after(D_MINOR, F, &[C7, F_MAJOR, &["D", "F", "A"]]).has_left(D_MINOR));
}

#[test]
fn a_key_stays_beside_the_key_of_its_dominant() {
    let b_flat_minor = Key::new(-2, Mode::Minor);
    assert!(!after(b_flat_minor, F, &[C7, F_MAJOR]).has_left(b_flat_minor));
}

#[test]
fn a_major_key_is_left_behind_too() {
    let b_minor = Key::new(5, Mode::Minor);
    let chords: &[&[&str]] = &[&["F#", "A#", "C#", "E"], &["B", "D", "F#"]];
    assert!(after(D_MAJOR, b_minor, chords).has_left(D_MAJOR));
}
