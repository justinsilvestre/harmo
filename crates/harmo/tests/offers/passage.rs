//! The readings offered in one of the open passages analyzed by experts, for the tests of the rules that offer them.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::{Listing, listing};
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use std::path::Path;
use std::sync::Arc;

/// The readings offered of the passage at the time `at`, once `lag` quarter notes more have been heard.
pub fn listing_at(passage: &str, at: f64, lag: f64) -> Arc<Listing> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/expert_passages/scores");
    let score = read_score(&folder.join(format!("{passage}.musicxml"))).unwrap();
    let slices = slice_score(&score);
    let now = slices.partition_point(|slice| slice.start < at - 1e-6);
    listing_of(&slices, now, lag)
}

/// The readings offered of the slice `now`, once `lag` quarter notes more have been heard.
fn listing_of(slices: &[Slice], now: usize, lag: f64) -> Arc<Listing> {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default();
    let analysis = analyze(slices, &rules, &config.engine);
    listing(&Heard::at(&analysis, slices, now, lag), &config).unwrap()
}

/// Those readings, each with the rule that let it in.
pub fn offered(passage: &str, at: f64, lag: f64) -> Vec<(String, &'static str)> {
    named(&listing_at(passage, at, lag))
}

/// The readings offered of the slice `now`, once `lag` quarter notes more have been heard, each with the rule that let it in.
pub fn offered_of(slices: &[Slice], now: usize, lag: f64) -> Vec<(String, &'static str)> {
    named(&listing_of(slices, now, lag))
}

fn named(listing: &Listing) -> Vec<(String, &'static str)> {
    let named = |given: &harmo::offers::offered::by_states::Given| {
        let label = given.label();
        (format!("{} in {}", label.figure(), label.key.name()), given.from().next().unwrap().1.step())
    };
    listing.given().iter().map(named).collect()
}
