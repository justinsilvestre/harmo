//! Tests of `harmo::rules`.

mod chord;
mod earlier_music;
mod function;
mod key;

use harmo::engine::rule::Rule;
use harmo::rules::*;

#[test]
fn every_parameter_is_read_from_its_own_position() {
    let is_in_place = |rule: &Rule| rule.params.iter().enumerate().all(|(i, p)| p.index == i);
    assert!(default_rules().iter().all(is_in_place));
}

#[test]
fn every_principle_points_to_one_of_its_rules_citations() {
    let is_cited = |rule: &Rule| rule.principles.iter().all(|p| p.citation < rule.citations.len());
    assert!(default_rules().iter().all(is_cited));
}

#[test]
fn every_weighted_rule_that_reports_findings_states_its_principle() {
    let unstated: Vec<&str> = default_rules()
        .iter()
        .filter(|rule| {
            rule.default_weight != 0.0 && !rule.explainers.is_empty() && rule.principles.is_empty()
        })
        .map(|rule| rule.id)
        .collect();
    assert!(unstated.is_empty(), "{unstated:?}");
}

/// Returns the rules whose hook receives the state of another layer than that of the rule's topic.
fn rules_outside_their_layer() -> Vec<&'static str> {
    let is_outside = |rule: &&Rule| rule.hooks.iter().any(|hook| hook.layer() != rule.topic.layer());
    default_rules().iter().filter(is_outside).map(|rule| rule.id).collect()
}

#[test]
fn every_rule_hooks_into_its_own_layer() {
    assert!(rules_outside_their_layer().is_empty());
}

#[test]
fn every_parameter_states_where_its_value_comes_from() {
    let has_provenance = |rule: &Rule| rule.params.iter().all(|p| !p.provenance.is_empty());
    assert!(default_rules().iter().all(has_provenance));
}
