use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::{Config, analyze};
use harmo::offers::config::OfferConfig;
use harmo::offers::interpretive_spans::*;
use harmo::output::analysis::{Status, build_output};
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use std::path::Path;

fn cadence() -> InterpretiveSpans {
    let score =
        read_score(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/cadence.musicxml")))
            .unwrap();
    let slices = slice_score(&score);
    let rules = RuleSet::new(default_rules(), &Weights::new()).unwrap();
    interpretive_spans(&analyze(&slices, &rules, &Config::default()), &slices, &OfferConfig::default())
}

/// Counts the spans that `analyze` marks as interpretive on the cadence.
fn marked_by_analyze() -> u64 {
    let config = OfferConfig::default();
    let score =
        read_score(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/cadence.musicxml")))
            .unwrap();
    let slices = slice_score(&score);
    let rules = RuleSet::new(default_rules(), &Weights::new()).unwrap();
    let output = build_output(&score, &slices, &analyze(&slices, &rules, &config.engine), &rules, &config);
    output.segments.iter().filter(|s| s.status == Status::Interpretive).count() as u64
}

#[test]
fn spans_are_marked_as_analyze_marks_them() {
    assert_eq!(cadence().marked[0], marked_by_analyze());
}

#[test]
fn every_margin_entry_holds_the_same_count() {
    let marked = cadence().marked;
    assert!(marked.iter().all(|&count| count == marked[0]));
}

#[test]
fn no_more_spans_are_marked_than_there_are() {
    let counts = cadence();
    assert!(counts.marked.iter().all(|&marked| marked <= counts.spans));
}

#[test]
fn merging_adds_marked_spans() {
    let mut counts = InterpretiveSpans { spans: 2, marked: [1, 1, 2, 2] };
    counts.merge(&InterpretiveSpans { spans: 1, marked: [0, 1, 1, 1] });
    assert_eq!(counts.marked, [1, 2, 3, 3]);
}
