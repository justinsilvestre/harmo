use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::{Config, analyze};
use harmo::output::slices::*;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use std::path::Path;

fn cadence_slices() -> Vec<SliceOutput> {
    let score = read_score(Path::new("../../tests/fixtures/cadence.musicxml")).unwrap();
    let slices = slice_score(&score);
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    slices_output(&score, &slices, &analyze(&slices, &rules, &Config::default()))
}

#[test]
fn each_slice_ends_where_the_next_begins() {
    assert!(cadence_slices().windows(2).all(|pair| pair[0].end == pair[1].start));
}

#[test]
fn a_slice_names_the_measure_it_begins_in() {
    assert_eq!(cadence_slices().last().unwrap().measure, "4");
}
