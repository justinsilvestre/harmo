//! Tests that the analysis document gives each span the key status the bench finds for its first slice.

use crate::common::{Analyzed, analyze_fixture_with};
use harmo::engine::history::segment_at;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::key_status::{KeyRivalry, KeyStatus, key_status_with};
use harmo::offers::main_line::main_line;
use harmo::output::analysis::SegmentOutput;

/// The first slice of each span of the main line.
fn span_starts(analyzed: &Analyzed) -> Vec<usize> {
    let line = main_line(&analyzed.analysis, &analyzed.slices, &analyzed.config);
    line.iter().map(|chord| chord.span.slices.0).collect()
}

/// The bench's key status of the first slice of each span of the main line.
fn bench_statuses(analyzed: &Analyzed) -> Vec<KeyStatus> {
    let config = &analyzed.config;
    let status = |at| {
        key_status_with(&Heard::at(&analyzed.analysis, &analyzed.slices, at, config.offer_lag), config)
            .unwrap()
    };
    span_starts(analyzed).into_iter().map(status).collect()
}

#[test]
fn a_span_is_open_in_key_when_the_bench_finds_its_first_slice_open() {
    let analyzed = analyze_fixture_with("cadence", OfferConfig::default());
    let expected: Vec<bool> = bench_statuses(&analyzed).iter().map(|s| s.is_open()).collect();
    let actual: Vec<bool> =
        analyzed.output.segments.iter().map(|s| s.key_status.as_ref().unwrap().open).collect();
    assert!(expected.contains(&true) && actual == expected);
}

#[test]
fn a_span_leads_with_the_key_of_the_best_hypothesis_of_its_beam() {
    let analyzed = analyze_fixture_with("cadence", OfferConfig::default());
    let starts = span_starts(&analyzed);
    let key_of = |(status, at): (KeyStatus, usize)| {
        segment_at(&analyzed.analysis, status.leader, at).unwrap().function.key.name()
    };
    let expected: Vec<String> = bench_statuses(&analyzed).into_iter().zip(starts).map(key_of).collect();
    let leading = |s: &SegmentOutput| s.key_status.as_ref().unwrap().leading_key.clone();
    let actual: Vec<String> = analyzed.output.segments.iter().map(leading).collect();
    assert_eq!(actual, expected);
}

#[test]
fn the_tonic_against_the_subdominant_key_is_a_common_chord_rivalry() {
    let analyzed = analyze_fixture_with("cadence", OfferConfig::default());
    let status = analyzed.output.segments[1].key_status.as_ref().unwrap();
    let rival = status.rival.as_ref().unwrap();
    let mut keys = [status.leading_key.as_str(), rival.key.as_str()];
    keys.sort();
    assert_eq!((keys, rival.rivalry), (["C", "F"], KeyRivalry::CommonChord));
}
