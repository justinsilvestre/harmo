//! Tests of `harmo::engine::path`.

mod score;

use harmo::engine::path::{SegmentReading, segments_ending_after, segments_of};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Config, analyze};
use harmo::engine::test_layers::i_v_i;

fn spans(segments: &[SegmentReading]) -> Vec<(f64, f64)> {
    segments.iter().map(|s| (s.start, s.end)).collect()
}

#[test]
fn the_segments_ending_after_an_offset_are_those_of_the_whole_path_that_end_after_it() {
    let (slices, rules) =
        (i_v_i(), RuleSet::new(harmo::rules::default_rules(), &Default::default()).unwrap());
    let analysis = analyze(&slices, &rules, &Config::default());
    let agrees = |&(hypothesis, _): &_, after: f64| {
        let mut whole = segments_of(&analysis, &slices, hypothesis);
        whole.retain(|s| s.end > after);
        spans(&segments_ending_after(&analysis.layers, &slices, hypothesis, after)) == spans(&whole)
    };
    let offsets = [-1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 6.0, 100.0];
    assert!(analysis.settled.iter().all(|entry| offsets.iter().all(|&after| agrees(entry, after))));
}
