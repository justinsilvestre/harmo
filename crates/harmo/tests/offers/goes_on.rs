//! Tests of `harmo::offers::order::goes_on`.

use super::passage::offered;

/// Whether the reading is offered because its chord goes on at the moment.
fn goes_on(readings: &[(String, &'static str)], name: &str) -> bool {
    readings.iter().any(|(reading, step)| reading == name && *step == "offer.goes_on")
}

/// In m. 3 of cad-7-77b, the thirds C♯–E, B–D and A–C♯ sound on three beats of a bar over E. The E after B–D belongs to V⁷, which comes between two statements of I in A major.
#[test]
fn a_chord_goes_on_through_one_on_a_weaker_beat() {
    let readings = offered("cad-7-77b", 3.75, f64::INFINITY);
    assert!(readings.iter().any(|(name, _)| name == "V7 in A"), "{readings:?}");
    assert!(goes_on(&readings, "I in A"), "{readings:?}");
}

#[test]
fn a_chord_goes_on_through_another_only_once_it_is_heard_again() {
    let readings = offered("cad-7-77b", 3.75, 0.25);
    assert!(!goes_on(&readings, "I in A"), "{readings:?}");
}

/// On beat 3 of m. 28 of asc-10-18a, B♭–D goes to A♭–C and back within V⁷ of E♭ major.
#[test]
fn a_chord_goes_on_from_the_beat() {
    let readings = offered("asc-10-18a", 2.5, f64::INFINITY);
    assert!(goes_on(&readings, "V7 in Eb"), "{readings:?}");
}
