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

/// Counts the spans that `analyze` marks as interpretive on the cadence at the margin `margin`.
fn marked_by_analyze(margin: f32) -> u64 {
    marked_by_analyze_with(OfferConfig { interpretive_margin: margin, ..OfferConfig::default() })
}

fn marked_by_analyze_with(config: OfferConfig) -> u64 {
    let score =
        read_score(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/cadence.musicxml")))
            .unwrap();
    let slices = slice_score(&score);
    let rules = RuleSet::new(default_rules(), &Weights::new()).unwrap();
    let output = build_output(&score, &slices, &analyze(&slices, &rules, &config.engine), &rules, &config);
    output.segments.iter().filter(|s| s.status == Status::Interpretive).count() as u64
}

#[test]
fn spans_are_marked_as_analyze_marks_them_at_a_narrow_margin() {
    assert_eq!(cadence().marked[0], marked_by_analyze(MARGINS[0]));
}

#[test]
fn spans_are_marked_as_analyze_marks_them_at_the_widest_margin() {
    assert_eq!(cadence().marked[3], marked_by_analyze(MARGINS[3]));
}

#[test]
fn the_offer_margin_does_not_change_the_spans_marked() {
    let config =
        OfferConfig { interpretive_margin: MARGINS[0], offer_margin: MARGINS[3], ..OfferConfig::default() };
    assert_eq!(cadence().marked[0], marked_by_analyze_with(config));
}

#[test]
fn a_wider_margin_marks_no_fewer_spans() {
    let marked = cadence().marked;
    assert!(marked.windows(2).all(|pair| pair[0] <= pair[1]));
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
