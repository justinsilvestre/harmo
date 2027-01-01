//! Tests of `harmo::offers::order::real_bass`.

use super::passage::offered;

const REAL_BASS: &str = "offer.real_bass";

/// Whether the reading is offered because of the chord's real bass.
fn is_over_real_bass(readings: &[(String, &'static str)], name: &str) -> bool {
    readings.iter().any(|(reading, step)| reading == name && *step == REAL_BASS)
}

/// In measure 4 of asc-15-1, B3 is in the bass of the tonic on the first beat and G2 on the second.
#[test]
fn a_chord_is_heard_over_the_lowest_of_its_basses() {
    let readings = offered("asc-15-1", 6.0, f64::INFINITY);
    assert!(readings.iter().any(|(name, _)| name == "I6 in G"), "{readings:?}");
    assert!(is_over_real_bass(&readings, "I in G"), "{readings:?}");
}

#[test]
fn a_later_bass_counts_only_once_it_is_heard() {
    let readings = offered("asc-15-1", 6.0, 0.5);
    assert!(!is_over_real_bass(&readings, "I in G"), "{readings:?}");
}

/// In pis-14-8, D stays in the bass under I, IV and V⁷.
#[test]
fn a_six_four_over_a_pedal_is_named_in_root_position() {
    let readings = offered("pis-14-8", 3.0, f64::INFINITY);
    assert!(readings.iter().any(|(name, _)| name == "IV64 in D"), "{readings:?}");
    assert!(is_over_real_bass(&readings, "IV in D"), "{readings:?}");
}

#[test]
fn a_bass_is_heard_as_a_pedal_only_once_another_chord_follows_over_it() {
    let readings = offered("pis-14-8", 3.0, 0.5);
    assert!(!is_over_real_bass(&readings, "IV in D"), "{readings:?}");
}

/// On beat 1 of m. 12 of cf-9-5, C minor sounds over C. On beat 3, G and B sound, and B goes on to C.
#[test]
fn a_chord_may_be_held_over_its_root_under_another() {
    let readings = offered("cf-9-5", 18.0, f64::INFINITY);
    assert_eq!(readings[0].0, "V7 in c", "{readings:?}");
    assert!(is_over_real_bass(&readings, "i in c"), "{readings:?}");
}

/// In m. 3 of asc-15-2, C♯ is in the bass under A and G, and the lower A comes on beat 3.
#[test]
fn a_chord_is_heard_over_the_bass_that_sounds_before_its_real_bass() {
    let readings = offered("asc-15-2", 10.5, f64::INFINITY);
    assert_eq!(readings[0].0, "V65/V in G", "{readings:?}");
    assert!(is_over_real_bass(&readings, "V7/V in G"), "{readings:?}");
}
