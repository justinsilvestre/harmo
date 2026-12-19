//! Tests of `harmo::engine::trace`.

mod difference;

use harmo::engine::path::segments_of;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Config, analyze};
use harmo::engine::test_layers::i_v_i;
use harmo::engine::trace::*;

fn agree(pairs: &[(f32, f32)]) -> bool {
    !pairs.is_empty()
        && pairs.iter().all(|(traced, score)| (traced - score).abs() < 1e-3 * score.abs().max(1.0))
}

/// For every segment of every hypothesis at the end of I–V–I and every rule that reports findings,
/// returns the rule's traced evidence beside the sum of its findings' evidence.
fn findings_beside_traces() -> Vec<(f32, f32)> {
    let (slices, rules) =
        (i_v_i(), RuleSet::new(harmo::rules::default_rules(), &Default::default()).unwrap());
    let analysis = analyze(&slices, &rules, &Config::default());
    let mut pairs = Vec::new();
    for &(hypothesis, _) in &analysis.settled {
        for segment in segments_of(&analysis, &slices, hypothesis) {
            let traced = trace_segment(&analysis, &slices, &rules, &segment);
            let found =
                trace_findings(&analysis.layers, (&slices, segment.slices), &rules, segment.hypothesis);
            for rule in rules.rules.iter().filter(|r| !r.explainers.is_empty()) {
                let raw = traced.iter().filter(|c| c.rule == rule.id).map(|c| c.raw).sum();
                pairs.push((raw, found.iter().filter(|f| f.rule == rule.id).map(|f| f.raw).sum()));
            }
        }
    }
    pairs
}

#[test]
fn the_findings_of_a_rule_sum_to_its_traced_evidence() {
    assert!(agree(&findings_beside_traces()));
}
