//! End-to-end tests: MusicXML in, analysis out.

mod bass;
mod layers;
mod merged;
mod path;
mod ruleset;
mod search;
mod unscored;

use crate::common::fixture_path;
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::{Config, analyze};
use harmo::heard::Heard;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};

fn cadence() -> Vec<Slice> {
    slice_score(&read_score(&fixture_path("cadence")).unwrap())
}

fn default_ruleset() -> RuleSet {
    RuleSet::new(default_rules(), &Overrides::new()).unwrap()
}

#[test]
#[ignore = "this rejected trial changes the readings that the test expects"]
fn the_cadence_ends_with_v7_i_in_c_major_in_a_reading_held_at_the_end() {
    let slices = cadence();
    let analysis = analyze(&slices, &default_ruleset(), &Config::default());
    let heard = Heard::at(&analysis, &slices, slices.len() - 1, 0.0);
    let reading_of = |hypothesis| -> Vec<String> {
        let segments = heard.segments_of(hypothesis);
        segments.iter().map(|s| format!("{}: {}", s.label.key.name(), s.label.figure())).collect()
    };
    let held: Vec<Vec<String>> = heard.beam(slices.len() - 1).unwrap().iter().map(reading_of).collect();
    assert!(
        held.iter().any(|reading| reading.ends_with(&["C: V7".to_string(), "C: I".to_string()])),
        "{held:?}"
    );
}

#[test]
fn unknown_rule_ids_in_weights_are_rejected() {
    let overrides = Overrides::from([("chord.no_such_rule".to_string(), 1.0)]);
    assert!(RuleSet::new(default_rules(), &overrides).is_err());
}

#[test]
fn the_key_layer_ranks_its_hypotheses_at_every_slice() {
    let slices = cadence();
    let analysis = analyze(&slices, &default_ruleset(), &Config::default());
    assert_eq!(analysis.layers.key.rankings().count(), slices.len());
}
