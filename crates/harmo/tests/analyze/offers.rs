//! End-to-end tests that the analysis document offers each span the readings the bench offers.

use crate::common::{Analyzed, analyze_fixture};
use harmo::heard::Heard;
use harmo::offers::layer::ChordName;
use harmo::offers::layer::heard::layer_offers_at;
use harmo::offers::main_line::main_line;
use harmo::offers::offer::pool::{Futures, OfferPool};
use harmo::offers::offered::holders::offered_from;
use harmo::output::analysis::{SegmentOutput, Status};
use harmo::output::offers::JointOfferOutput;
use harmo::pitch::tpc_name;

/// The first slice of each span of the main line.
fn span_starts(analyzed: &Analyzed) -> Vec<usize> {
    let line = main_line(&analyzed.analysis, &analyzed.slices, &analyzed.config);
    line.iter().map(|chord| chord.span.slices.0).collect()
}

#[test]
fn each_span_offers_the_joint_readings_the_bench_offers_for_its_first_slice() {
    let analyzed = analyze_fixture("cadence");
    let bench = |at: usize| -> Vec<(String, String)> {
        let heard = Heard::at(&analyzed.analysis, &analyzed.slices, at, analyzed.config.offer_lag);
        let pool = OfferPool::for_offers(&heard, &analyzed.config).unwrap();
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
fn a_span_is_interpretive_exactly_when_another_reading_is_offered() {
    let analyzed = analyze_fixture("cadence");
    let agrees = |s: &SegmentOutput| {
        let has_rival = s.offered.joint.iter().any(|o| o.reading != s.reading);
        has_rival == (s.status == Status::Interpretive)
    };
    assert!(analyzed.output.segments.iter().all(agrees));
}

#[test]
fn a_chord_offer_names_its_roman_numeral_exactly_when_it_is_a_figure_heard_at_the_beat() {
    let analyzed = analyze_fixture("cadence");
    let chords = analyzed.output.segments.iter().flat_map(|span| &span.offered.chords);
    assert!(chords.into_iter().all(|chord| chord.heard_as.is_some() == chord.heard_at_beat));
}

#[test]
fn each_span_offers_once_settled_the_joint_readings_the_bench_judges_for_its_first_slice() {
    let analyzed = analyze_fixture("cadence");
    let settled = analyzed.config.settled();
    let bench = |at: usize| -> Vec<(String, String)> {
        let heard = Heard::at(&analyzed.analysis, &analyzed.slices, at, settled.offer_lag);
        let pool = OfferPool::for_offers(&heard, &settled).unwrap();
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

#[test]
fn the_futures_of_the_whole_piece_are_those_of_each_moment_read_at_its_end() {
    let analyzed = analyze_fixture("cadence");
    let last = analyzed.slices.len() - 1;
    let at = |now: usize| Heard::through(&analyzed.analysis, &analyzed.slices, now, last);
    let held: Vec<_> = at(0).latest_beam().expect("a beam at the end").iter().collect();
    let whole = Futures::of(&at(0), 0, &held);
    for heard in (0..=last).map(at) {
        let own = Futures::of(&heard, heard.now(), &held);
        let states = own.states_at(&heard);
        assert!(!states.is_empty());
        assert_eq!(whole.states_at(&heard), states);
        for state in states {
            assert_eq!(whole.chord_ends(&heard, state), own.chord_ends(&heard, state));
            assert_eq!(whole.tonics_through(state), own.tonics_through(state));
        }
    }
}
