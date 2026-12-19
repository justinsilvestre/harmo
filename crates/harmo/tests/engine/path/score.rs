use harmo::engine::model::KeyHypothesisId;
use harmo::engine::path::score::*;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::Analysis;
use harmo::engine::search::{Config, analyze};
use harmo::engine::test_layers::i_v_i;

#[test]
fn what_a_segment_had_heard_by_its_first_slice_lasts_one_slice() {
    let (slices, rules) =
        (i_v_i(), RuleSet::new(harmo::rules::default_rules(), &Default::default()).unwrap());
    let analysis = analyze(&slices, &rules, &Config::default());
    let best = analysis.settled[0].0;
    let path = path_of(&analysis, &slices, best);
    let first = path[0].slices.0;
    assert_eq!(
        heard_by(&analysis.layers, best_in_first(&analysis, best), first).duration,
        slices[first].duration
    );
}

/// Returns the last hypothesis of the first segment on the path to `last`.
fn best_in_first(analysis: &Analysis, last: KeyHypothesisId) -> KeyHypothesisId {
    analysis.layers.key.path_back(last).last().unwrap()
}
