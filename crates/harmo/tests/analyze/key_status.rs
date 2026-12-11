//! Tests that the analysis document gives each span the key status the bench finds for its first slice.

use crate::common::{Analyzed, analyze_fixture_with};
use harmo::engine::history::segment_at;
use harmo::engine::path::settled_segments;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::key_status::{KeyRivalry, KeyStatus, key_status_at};
use harmo::output::analysis::SegmentOutput;
use harmo::output::key::status::RivalKeyOutput;

/// The bench's key status of the first slice of each span of the hypothesis ranked first at the end.
fn bench_statuses(analyzed: &Analyzed) -> Vec<KeyStatus> {
    let config = &analyzed.config;
    let status =
        |at| key_status_at(&Heard::at(&analyzed.analysis, &analyzed.slices, at, config.offer_lag)).unwrap();
    settled_segments(&analyzed.analysis, &analyzed.slices).iter().map(|s| status(s.slices.0)).collect()
}

fn rivals(analyzed: &Analyzed) -> Vec<&RivalKeyOutput> {
    analyzed.output.segments.iter().filter_map(|s| s.key_status.as_ref()?.rival.as_ref()).collect()
}

#[test]
fn a_span_is_open_in_key_when_the_bench_finds_its_first_slice_open() {
    let analyzed = analyze_fixture_with("cadence", OfferConfig::default());
    let margin = analyzed.config.interpretive_margin;
    let expected: Vec<bool> = bench_statuses(&analyzed).iter().map(|s| s.is_open(margin)).collect();
    let actual: Vec<bool> =
        analyzed.output.segments.iter().map(|s| s.key_status.as_ref().unwrap().open).collect();
    assert!(expected.contains(&true) && actual == expected);
}

#[test]
fn a_span_leads_with_the_key_of_the_best_hypothesis_of_its_beam() {
    let analyzed = analyze_fixture_with("cadence", OfferConfig::default());
    let starts = settled_segments(&analyzed.analysis, &analyzed.slices).into_iter().map(|s| s.slices.0);
    let key_of = |(status, at): (KeyStatus, usize)| {
        segment_at(&analyzed.analysis, status.leader, at).unwrap().function.key.name()
    };
    let expected: Vec<String> = bench_statuses(&analyzed).into_iter().zip(starts).map(key_of).collect();
    let leading = |s: &SegmentOutput| s.key_status.as_ref().unwrap().leading_key.clone();
    let actual: Vec<String> = analyzed.output.segments.iter().map(leading).collect();
    assert_eq!(actual, expected);
}

#[test]
fn a_rival_key_evidence_adds_up_to_its_score_gap() {
    let analyzed = analyze_fixture_with("cadence", OfferConfig::default());
    let is_balanced =
        |r: &&RivalKeyOutput| (r.evidence.iter().map(|d| d.amount).sum::<f32>() - r.score_gap).abs() < 0.02;
    assert!(rivals(&analyzed).iter().all(is_balanced));
}

#[test]
fn the_tonic_against_the_subdominant_key_is_a_common_chord_rivalry() {
    let analyzed = analyze_fixture_with("cadence", OfferConfig::default());
    let rival = analyzed.output.segments[1].key_status.as_ref().unwrap().rival.as_ref().unwrap();
    assert_eq!((rival.key.as_str(), rival.rivalry), ("F", KeyRivalry::CommonChord));
}

#[test]
fn a_rival_key_beyond_the_key_offer_margin_is_left_out() {
    let analyzed =
        analyze_fixture_with("cadence", OfferConfig { key_offer_margin: 0.5, ..OfferConfig::default() });
    assert!(rivals(&analyzed).is_empty());
}
