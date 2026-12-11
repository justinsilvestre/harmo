use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Config, analyze};
use harmo::engine::test_layers::i_v_i;
use harmo::engine::trace::difference::*;

#[test]
fn the_differences_add_up_to_the_score_gap() {
    let (slices, rules) =
        (i_v_i(), RuleSet::new(harmo::rules::default_rules(), &Default::default()).unwrap());
    let analysis = analyze(&slices, &rules, &Config::default());
    let beam = analysis.layers.key.ranking(slices.len() - 1).unwrap();
    let (first, second) = (beam.get(0), beam.get(1));
    let (differences, _) = trace_difference(&analysis, &slices, &rules, (first, second));
    let gap = analysis.layers.score(first) - analysis.layers.score(second);
    let total: f32 = differences.iter().map(|d| d.amount).sum();
    assert!((total - gap).abs() < 0.02, "total {total}, gap {gap}");
}
