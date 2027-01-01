//! Tests of `harmo::offers::offered::from_home`, on the slow movement of Tchaikovsky's Fifth Symphony, whose third and second
//! degrees each have a dominant of their own before D major returns.

use super::passage::offered;
use harmo::offers::config::OfferConfig;

/// When F♯ minor arrives, at bar 4 of the file, in quarter notes.
const THIRD: f64 = 21.0;

#[test]
fn a_chord_of_a_key_visited_is_named_from_home_once_home_comes_back() {
    let readings = offered("kpa-17-15", THIRD, f64::INFINITY);
    assert!(readings.contains(&("i in f#".into(), "held")), "{readings:?}");
    assert!(readings.contains(&("iii in D".into(), "offer.from_home")), "{readings:?}");
}

#[test]
fn nothing_is_named_from_home_before_home_comes_back() {
    let readings = offered("kpa-17-15", THIRD, OfferConfig::default().settled_lag);
    assert!(readings.iter().any(|(name, _)| name == "i in f#"), "{readings:?}");
    assert!(readings.iter().all(|(_, step)| *step != "offer.from_home"), "{readings:?}");
}
