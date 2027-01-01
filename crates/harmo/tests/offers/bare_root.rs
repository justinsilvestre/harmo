//! Tests of `harmo::offers::order::bare_root`.

use super::passage::offered;

/// Whether the reading is offered because its root, alone or with its fifth, states it.
fn is_bare(readings: &[(String, &'static str)], name: &str) -> bool {
    readings.iter().any(|(reading, step)| reading == name && *step == "offer.bare_root")
}

/// In the upbeat of cad-3-80, B♭ sounds alone three times before the first chord, E♭ major.
#[test]
fn the_fifth_degree_alone_states_the_dominant() {
    let readings = offered("cad-3-80", 0.0, f64::INFINITY);
    assert!(is_bare(&readings, "V in Eb"), "{readings:?}");
}

/// On beat 2 of m. 4 of cad-7-77b, only A and E sound, with E in the bass.
#[test]
fn the_tonic_and_its_fifth_state_the_tonic_triad() {
    let readings = offered("cad-7-77b", 5.5, f64::INFINITY);
    assert!(is_bare(&readings, "I64 in A"), "{readings:?}");
}

/// On beat 2 of m. 3 of cad-7-77b, A and C♯ sound: the third is there, and other rules answer for the chord.
#[test]
fn a_chord_with_its_third_is_not_bare() {
    let readings = offered("cad-7-77b", 4.0, f64::INFINITY);
    assert!(readings.iter().all(|(_, step)| *step != "offer.bare_root"), "{readings:?}");
}

/// On beat 2 of m. 7 of cad-3-80, B♭ sounds alone, and D joins it before the chord is heard whole.
#[test]
fn a_bare_root_goes_on_from_the_beat() {
    let readings = offered("cad-3-80", 21.0, f64::INFINITY);
    assert!(is_bare(&readings, "V in Eb"), "{readings:?}");
}

/// In m. 15 of tps-5-13, E♯ goes to F♯ in octaves.
#[test]
fn a_tonic_alone_states_its_triad_after_its_dominant() {
    let readings = offered("tps-5-13", 43.0, f64::INFINITY);
    assert!(is_bare(&readings, "i in f#"), "{readings:?}");
}

/// On beat 4 of m. 2 of kpa-8-14, only D and F sound, over D, after the dominant of B♭ major. The authors hear I⁶ there, without its root.
#[test]
fn the_tonic_after_its_dominant_is_heard_without_its_root() {
    let readings = offered("kpa-8-14", 7.0, f64::INFINITY);
    assert!(is_bare(&readings, "I6 in Bb"), "{readings:?}");
    assert_eq!(readings[0].0, "I6 in Bb", "{readings:?}");
}

/// In m. 3 of cad-7-77b, E sounds under B and D after the C♯–E that stated the tonic: B and D are no notes of it.
#[test]
fn the_tonic_without_its_root_lasts_only_while_its_notes_sound() {
    let readings = offered("cad-7-77b", 3.0, f64::INFINITY);
    assert!(is_bare(&readings, "I6 in A"), "{readings:?}");
    let readings = offered("cad-7-77b", 3.5, f64::INFINITY);
    assert!(!is_bare(&readings, "I6 in A"), "{readings:?}");
}
