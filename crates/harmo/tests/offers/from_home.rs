//! Tests of `harmo::offers::offered::from_home`, on the slow movement of Tchaikovsky's Fifth Symphony, whose third and second
//! degrees each have a dominant of their own before D major returns.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::engine::test_layers::slice_of;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::listing;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::label::Label;
use std::path::Path;

/// When F♯ minor arrives, at bar 4 of the file, in quarter notes.
const THIRD: f64 = 21.0;

/// The readings offered of the slice at a time once so much more has been heard, each with the rule that let it in.
fn offered(at: f64, lag: f64) -> Vec<(String, &'static str)> {
    let path = "../../tools/expert_passages/scores/kpa-17-15.musicxml";
    let score = read_score(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    let slices = slice_score(&score);
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default();
    let analysis = analyze(&slices, &rules, &config.engine);
    let now = slices.partition_point(|slice| slice.start < at - 1e-6);
    let listing = listing(&Heard::at(&analysis, &slices, now, lag), &config).unwrap();
    let named = |given: &harmo::offers::offered::by_states::Given| {
        let label = given.label();
        (format!("{} in {}", label.figure(), label.key.name()), given.from()[0].1.step())
    };
    listing.given().iter().map(named).collect()
}

#[test]
fn a_chord_of_a_key_visited_is_named_from_home_once_home_comes_back() {
    let readings = offered(THIRD, f64::INFINITY);
    assert!(readings.contains(&("i in f#".into(), "held")), "{readings:?}");
    assert!(readings.contains(&("iii in D".into(), "offer.from_home")), "{readings:?}");
}

#[test]
fn nothing_is_named_from_home_before_home_comes_back() {
    let readings = offered(THIRD, OfferConfig::default().settled_lag);
    assert!(readings.iter().any(|(name, _)| name == "i in f#"), "{readings:?}");
    assert!(readings.iter().all(|(_, step)| *step != "offer.from_home"), "{readings:?}");
}

/// Half notes that go through G major as the slow movement of Mozart's K. 545 does in mm. 69–70: F–A–C, then V65/IV and IV.
fn by_way_of_the_subdominant() -> Vec<Slice> {
    let tonic = vec![("G", 43), ("G", 55), ("B", 59), ("D", 62)];
    let dominant = vec![("D", 50), ("F#", 54), ("A", 57), ("C", 60)];
    let chords = [
        tonic.clone(),
        dominant.clone(),
        tonic.clone(),
        vec![("A", 45), ("F", 53), ("C", 60), ("F", 65)],
        vec![("B", 47), ("F", 53), ("G", 55), ("D", 62)],
        vec![("C", 48), ("E", 52), ("G", 55), ("C", 60)],
        dominant,
        tonic,
    ];
    let slice = |(at, notes): (usize, &Vec<(&str, i32)>)| {
        let metric_level = if at % 2 == 0 { 4 } else { 3 };
        Slice { duration: 2.0, metric_level, measure: at / 2, ..slice_of(2.0 * at as f64, notes) }
    };
    chords.iter().enumerate().map(slice).collect()
}

/// IV6/IV says which chord comes next. Which keys the listener hears come and go is read from the other names.
#[test]
fn the_keys_heard_are_read_from_no_name_by_the_dominant_that_follows() {
    let slices = by_way_of_the_subdominant();
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default();
    let analysis = analyze(&slices, &rules, &config.engine);
    let listing = listing(&Heard::at(&analysis, &slices, 3, f64::INFINITY), &config).unwrap();
    let is_named_so = |label: Label| label.figure() == "IV6/IV";
    assert!(listing.ranked_first().any(is_named_so), "{:?}", listing.labels().collect::<Vec<_>>());
    assert!(!listing.first_besides_preparing().any(is_named_so));
    assert!(listing.first_besides_preparing().next().is_some());
}
