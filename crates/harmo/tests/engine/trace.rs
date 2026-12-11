//! Tests of `harmo::engine::trace`.

mod difference;
mod lead_in;

use harmo::engine::chord::hooks::ChordHistory;
use harmo::engine::key::contexts::KeyHistory;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::path::segments_of;
use harmo::engine::rule::Layer;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::exits::{chord_close, key_close};
use harmo::engine::search::{Config, analyze};
use harmo::engine::test_layers::i_v_i;
use harmo::engine::trace::*;

/// For each hypothesis at the end of I–V–I,
/// returns its trace's weighted sum in the given layer beside the score it should equal:
/// the ranking score for both layers together,
/// or for one layer, that layer's hypothesis's score plus the close of its last segment.
fn sums(layer: Option<Layer>) -> Vec<(f32, f32)> {
    let (slices, rules) =
        (i_v_i(), RuleSet::new(harmo::rules::default_rules(), &Default::default()).unwrap());
    let analysis = analyze(&slices, &rules, &Config::default());
    let layer_of = |id: &str| rules.rules.iter().find(|r| r.id == id).unwrap().layer();
    let traced = |hypothesis: KeyHypothesisId| -> f32 {
        let segments = segments_of(&analysis, &slices, hypothesis);
        let contributions = segments.iter().flat_map(|s| trace_segment(&analysis, &slices, &rules, s));
        contributions.filter(|c| layer.is_none_or(|l| layer_of(c.rule) == l)).map(|c| c.weighted).sum()
    };
    let expected = |&(hypothesis, score): &(KeyHypothesisId, f32)| match layer {
        Some(Layer::Chord) => {
            let chord_hypothesis = analysis.layers.chord_hypothesis_of(hypothesis);
            let reads = analysis.layers.key.get(hypothesis).reads;
            let history = ChordHistory::new(&analysis.layers, &slices, reads);
            chord_hypothesis.score + chord_close(history, &chord_hypothesis.unit, slices.len(), &rules)
        }
        Some(Layer::Key) => {
            let segment = analysis.layers.segment(hypothesis);
            let own = analysis.layers.key.get(hypothesis).score;
            let history = KeyHistory::new(&analysis.layers, &slices, hypothesis);
            own + key_close(history, &segment, slices.len(), &rules)
        }
        None => score,
    };
    analysis.settled.iter().map(|entry| (traced(entry.0), expected(entry))).collect()
}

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

#[test]
fn a_trace_sums_to_the_ranking_score_of_every_final_hypothesis() {
    assert!(agree(&sums(None)));
}

#[test]
fn the_chord_layer_of_a_trace_sums_to_the_chord_hypothesis_score_and_its_last_close() {
    assert!(agree(&sums(Some(Layer::Chord))));
}

#[test]
fn the_key_layer_of_a_trace_sums_to_the_key_hypothesis_score_and_its_last_close() {
    assert!(agree(&sums(Some(Layer::Key))));
}
