use harmo::engine::model::KeyHypothesisId;
use harmo::engine::path::score::*;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::Analysis;
use harmo::engine::search::{Config, analyze};
use harmo::engine::test_layers::i_v_i;

/// Returns the ranking score of the hypothesis ranked first at the end and the score of its path rebuilt and scored again.
fn scores() -> (f32, f32) {
    let (slices, rules) =
        (i_v_i(), RuleSet::new(harmo::rules::default_rules(), &Default::default()).unwrap());
    let analysis = analyze(&slices, &rules, &Config::default());
    let (best, score) = analysis.settled[0];
    let path = path_of(&analysis, &slices, best);
    let layers = path_layers(&path, (&slices, &analysis.layers.pitch));
    let rescored = rule_scores((&layers, &slices), &rules, &path, (0, path.len())).values().sum();
    (score, rescored)
}

#[test]
fn a_rebuilt_path_scores_as_the_search_scored_it() {
    let (score, rescored) = scores();
    assert!((score - rescored).abs() < 1e-3 * score.abs().max(1.0), "{score} against {rescored}");
}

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
