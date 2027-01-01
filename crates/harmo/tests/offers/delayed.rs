//! Tests of `harmo::offers::order::delayed`.

use super::passage::offered;

/// Whether the reading is offered because a six-four delays it.
fn is_delayed(readings: &[(String, &'static str)], name: &str) -> bool {
    readings.iter().any(|(reading, step)| reading == name && *step == "offer.delayed_dominant")
}

/// In m. 2 of cad-3-7, E–G♯ over B on the downbeat goes on to D♯–F♯ over the same bass.
#[test]
fn a_dominant_is_named_from_its_six_four_on() {
    let readings = offered("cad-3-7", 2.75, f64::INFINITY);
    assert!(is_delayed(&readings, "V in E"), "{readings:?}");
}

#[test]
fn a_dominant_is_named_from_its_six_four_on_only_once_it_has_come() {
    let readings = offered("cad-3-7", 2.5, 0.25);
    assert!(!is_delayed(&readings, "V in E"), "{readings:?}");
}
