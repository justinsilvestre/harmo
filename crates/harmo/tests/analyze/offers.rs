//! End-to-end tests that the analysis document offers each span the readings the bench offers.

use crate::common::{Analyzed, analyze_fixture, analyze_fixture_with};
use harmo::engine::path::settled_segments;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::layer::ChordName;
use harmo::offers::layer::heard::layer_offers_at;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offer::related_keys::RelatedKeyOffers;
use harmo::offers::offered::holders::offered_from;
use harmo::output::analysis::{SegmentOutput, Status};
use harmo::output::offers::JointOfferOutput;
use harmo::pitch::tpc_name;

/// The first slice of each span of the hypothesis ranked first at the end.
fn span_starts(analyzed: &Analyzed) -> Vec<usize> {
    settled_segments(&analyzed.analysis, &analyzed.slices).iter().map(|s| s.slices.0).collect()
}

#[test]
fn each_span_offers_the_joint_readings_the_bench_offers_for_its_first_slice() {
    let analyzed = analyze_fixture("cadence");
    let bench = |at: usize| -> Vec<(String, String)> {
        let heard = Heard::at(&analyzed.analysis, &analyzed.slices, at, analyzed.config.offer_lag);
        let pool = OfferPool::heard(&heard).unwrap();
        let offered = offered_from(&heard, &pool, &analyzed.config);
        offered.iter().map(|l| (l.key.name(), l.figure())).collect()
    };
    let expected: Vec<_> = span_starts(&analyzed).into_iter().map(bench).collect();
    let shown = |joint: &[JointOfferOutput]| -> Vec<(String, String)> {
        joint.iter().map(|o| (o.reading.key.clone(), o.reading.figure.clone())).collect()
    };
    let actual: Vec<_> = analyzed.output.segments.iter().map(|s| shown(&s.offered.joint)).collect();
    assert!(expected.iter().any(|offers| offers.len() > 1) && actual == expected);
}

#[test]
fn each_span_offers_the_keys_the_bench_offers_by_layer_for_its_first_slice() {
    let analyzed = analyze_fixture("cadence");
    let bench = |at: usize| -> Vec<String> {
        let offers = layer_offers_at(&analyzed.analysis, &analyzed.slices, at, &analyzed.config);
        offers.keys.iter().map(|k| k.name()).collect()
    };
    let expected: Vec<_> = span_starts(&analyzed).into_iter().map(bench).collect();
    let shown = |s: &SegmentOutput| -> Vec<String> { s.offered.keys.iter().map(|k| k.key.clone()).collect() };
    let actual: Vec<_> = analyzed.output.segments.iter().map(shown).collect();
    assert!(expected.iter().any(|keys| !keys.is_empty()) && actual == expected);
}

#[test]
fn each_span_offers_the_chords_the_bench_offers_by_layer_for_its_first_slice() {
    let analyzed = analyze_fixture("cadence");
    let bench = |at: usize| -> Vec<(String, u8)> {
        let offers = layer_offers_at(&analyzed.analysis, &analyzed.slices, at, &analyzed.config);
        let name = |c: &ChordName| (format!("{}{}", tpc_name(c.root), c.quality.label()), c.inversion);
        offers.chords.iter().map(name).collect()
    };
    let expected: Vec<_> = span_starts(&analyzed).into_iter().map(bench).collect();
    let shown = |s: &SegmentOutput| -> Vec<(String, u8)> {
        s.offered.chords.iter().map(|c| (c.chord.clone(), c.inversion)).collect()
    };
    let actual: Vec<_> = analyzed.output.segments.iter().map(shown).collect();
    assert!(expected.iter().any(|chords| !chords.is_empty()) && actual == expected);
}

#[test]
fn every_offered_reading_key_and_chord_has_a_trace() {
    let analyzed = analyze_fixture("cadence");
    let offered = analyzed.output.segments.iter().map(|s| &s.offered);
    let traces: Vec<usize> = offered
        .flat_map(|o| {
            let joint = o.joint.iter().map(|j| j.trace.len());
            let keys = o.keys.iter().map(|k| k.holder.trace.len());
            joint.chain(keys).chain(o.chords.iter().map(|c| c.holder.trace.len())).collect::<Vec<_>>()
        })
        .collect();
    assert!(!traces.is_empty() && traces.iter().all(|&count| count > 0));
}

#[test]
fn a_span_is_interpretive_exactly_when_another_reading_is_offered_within_the_interpretive_margin() {
    let defaults = OfferConfig::default();
    let within_margin = OfferConfig {
        offer_margin: defaults.interpretive_margin,
        related_key_offers: RelatedKeyOffers::Off,
        ..defaults
    };
    let analyzed = analyze_fixture_with("cadence", within_margin);
    let agrees = |s: &SegmentOutput| {
        let has_rival = s.offered.joint.iter().any(|o| o.reading != s.reading);
        has_rival == (s.status == Status::Interpretive)
    };
    assert!(analyzed.output.segments.iter().all(agrees));
}

#[test]
fn the_best_offered_key_falls_short_of_the_beam_by_nothing() {
    let analyzed = analyze_fixture("cadence");
    let first_shortfalls = analyzed.output.segments.iter().filter_map(|s| s.offered.keys.first());
    assert!(first_shortfalls.map(|k| k.holder.shortfall).all(|shortfall| shortfall == 0.0));
}

#[test]
fn a_chord_offer_names_its_roman_numeral_exactly_when_it_is_a_figure_heard_at_the_beat() {
    let analyzed = analyze_fixture("cadence");
    let chords = analyzed.output.segments.iter().flat_map(|span| &span.offered.chords);
    assert!(chords.into_iter().all(|chord| chord.heard_as.is_some() == chord.heard_at_beat));
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn each_span_offers_once_settled_the_joint_readings_the_bench_judges_for_its_first_slice() {
    let analyzed = analyze_fixture("cadence");
    let settled = analyzed.config.settled();
    let bench = |at: usize| -> Vec<(String, String)> {
        let heard = Heard::at(&analyzed.analysis, &analyzed.slices, at, settled.offer_lag);
        let pool = OfferPool::heard(&heard).unwrap();
        let offered = offered_from(&heard, &pool, &settled);
        offered.iter().map(|l| (l.key.name(), l.figure())).collect()
    };
    let expected: Vec<_> = span_starts(&analyzed).into_iter().map(bench).collect();
    let shown = |s: &SegmentOutput| -> Vec<(String, String)> {
        s.settled.joint.iter().map(|o| (o.reading.key.clone(), o.reading.figure.clone())).collect()
    };
    let actual: Vec<_> = analyzed.output.segments.iter().map(shown).collect();
    assert_eq!(actual, expected);
}
