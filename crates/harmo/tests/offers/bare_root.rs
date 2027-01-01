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
