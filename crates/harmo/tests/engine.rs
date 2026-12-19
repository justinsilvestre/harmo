//! End-to-end tests: MusicXML in, analysis out.

mod bass;
mod chord;
mod history;
mod layers;
mod merged;
mod path;
mod ruleset;
mod search;
mod trace;
mod unscored;

use crate::common::fixture_path;
use harmo::engine::path::settled_segments;
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::{Config, analyze};
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};

fn cadence() -> Vec<Slice> {
    slice_score(&read_score(&fixture_path("cadence")).unwrap())
}

fn default_ruleset() -> RuleSet {
    RuleSet::new(default_rules(), &Weights::new()).unwrap()
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn cadence_is_read_as_i_iv_v7_i_in_c_major() {
    let slices = cadence();
    let analysis = analyze(&slices, &default_ruleset(), &Config::default());
    let readings: Vec<String> = settled_segments(&analysis, &slices)
        .iter()
        .map(|s| format!("{}: {}", s.label.key.name(), s.label.figure()))
        .collect();
    assert_eq!(readings, ["C: I", "C: IV", "C: V7", "C: I"]);
}

#[test]
fn unknown_rule_ids_in_weights_are_rejected() {
    let weights = Weights::from([("chord.no_such_rule".to_string(), 1.0)]);
    assert!(RuleSet::new(default_rules(), &weights).is_err());
}

#[test]
fn the_key_layer_ranks_its_hypotheses_at_every_slice() {
    let slices = cadence();
    let analysis = analyze(&slices, &default_ruleset(), &Config::default());
    assert_eq!(analysis.layers.key.rankings().count(), slices.len());
}
