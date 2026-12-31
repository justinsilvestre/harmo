//! Tests of `harmo::offers::offered::from_home`, on the slow movement of Tchaikovsky's Fifth Symphony, whose third and second
//! degrees each have a dominant of their own before D major returns.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::listing;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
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
