use harmo::engine::key::contexts::{KeyDepartureContext, KeyHistory, KeyTransitionContext};
use harmo::engine::key::hooks::KeyHook;
use harmo::engine::model::{Function, Reading};
use harmo::engine::rule::{Hook, Rule};
use harmo::engine::rule::{Param, Topic};
use harmo::engine::ruleset::*;
use harmo::engine::test_layers::key_segment;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

const COST: Param = Param { index: 0, name: "cost", default: 1.0, unit: "", provenance: "" };

fn departure_cost(_: &KeyDepartureContext, params: &[f64]) -> f32 {
    -COST.read(params) as f32
}

fn rule_set_with(overrides: &[(&str, f32)]) -> Result<RuleSet, String> {
    let rule = Rule {
        id: "test.departure",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Key,
        summary: "",
        citations: &[],
        principles: &[],
        explainers: &[],
        default_weight: 0.5,
        params: &[COST],
        hooks: &[Hook::Key(KeyHook::Departure(departure_cost))],
    };
    RuleSet::new(vec![rule], &overrides.iter().map(|(k, v)| (k.to_string(), *v)).collect())
}

fn rule_set() -> RuleSet {
    rule_set_with(&[]).unwrap()
}

fn reading(tonic: &str) -> Reading {
    let tpc = tpc_from_name(tonic).unwrap();
    let chord = Chord::new(tpc, Quality::Major);
    Reading { chord, function: Function::diatonic(Key::new(tpc, Mode::Major)) }
}

fn slice() -> Slice {
    let (start, duration, notes, measure, metric_level, phrase) = (0.0, 1.0, vec![], 0, 0, 0);
    Slice {
        start,
        duration,
        notes,
        measure,
        metric_level,
        phrase,
        key_signature: None,
        replaces_ending: None,
    }
}

/// Scores moving from a C major segment to a reading in the given key.
fn transition_to(tonic: &str) -> f32 {
    transition_with(&rule_set(), tonic)
}

fn transition_with(rules: &RuleSet, tonic: &str) -> f32 {
    let (previous, slice) = (key_segment(reading("C")), slice());
    let history = KeyHistory::empty(&[]);
    let departures = rules.key.score_departures(&KeyDepartureContext::new(&previous, &slice, history));
    let next = reading(tonic);
    let context = KeyTransitionContext::new(Some(&previous), &next, &slice, history);
    rules.key.score_transition(&context, &departures)
}

#[test]
fn departure_scores_count_when_the_key_changes() {
    assert_eq!(transition_to("G"), -0.5);
}

#[test]
fn departure_scores_do_not_count_when_the_key_stays() {
    assert_eq!(transition_to("C"), 0.0);
}

#[test]
fn a_parameter_is_overridden_by_rule_id_and_name() {
    let rules = rule_set_with(&[("test.departure.cost", 2.0)]).unwrap();
    assert_eq!(transition_with(&rules, "G"), -1.0);
}

#[test]
fn an_unknown_parameter_is_an_error() {
    assert!(rule_set_with(&[("test.departure.costs", 2.0)]).is_err());
}

#[test]
fn overridden_parameters_are_listed() {
    let rules = rule_set_with(&[("test.departure.cost", 2.0)]).unwrap();
    assert_eq!(rules.overridden_params(), vec![("test.departure.cost".to_string(), 2.0)]);
}
