use harmo::engine::path::SegmentReading;
use harmo::engine::path::settled_segments;
use harmo::engine::ruleset::Overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::Analysis;
use harmo::engine::search::analyze;
use harmo::engine::test_layers::slice_of;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::output::moments::*;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::Slice;
use harmo::score::slicing::slice_score;
use std::path::Path;

/// The cadence fixture's slices and analysis, and the moments described from them.
fn cadence_moments() -> (Vec<Slice>, Analysis, Vec<MomentOutput>) {
    let score =
        read_score(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/cadence.musicxml")))
            .unwrap();
    moments_of(slice_score(&score))
}

/// The slices, analysis and moments of A minor, C, D7, G, in which the listener first hears
/// a chord in a key that the reading ranked first at the end gives up.
fn revised_moments() -> (Vec<Slice>, Analysis, Vec<MomentOutput>) {
    let a_minor = [("A", 45), ("C", 64), ("E", 69)];
    let c = [("C", 48), ("E", 64), ("G", 67)];
    let d7 = [("D", 50), ("F#", 66), ("A", 69), ("C", 72)];
    let g = [("G", 43), ("B", 62), ("D", 67)];
    let chords: [&[(&str, i32)]; 4] = [&a_minor, &c, &d7, &g];
    moments_of(chords.iter().enumerate().map(|(i, chord)| slice_of(i as f64, chord)).collect())
}

fn moments_of(slices: Vec<Slice>) -> (Vec<Slice>, Analysis, Vec<MomentOutput>) {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let analysis = analyze(&slices, &rules, &OfferConfig::default().engine);
    let moments = moments_output(&analysis, &slices);
    (slices, analysis, moments)
}

/// For each listed segment, whether the reading ranked first at the end keeps it.
fn kept(analysis: &Analysis, slices: &[Slice], moments: &[MomentOutput]) -> Vec<bool> {
    let top = held_segments(&settled_segments(analysis, slices));
    let is_kept = |held: &HeldSegmentOutput| {
        top.iter().any(|t| t.start == held.start && t.reading == held.reading && t.end >= held.end)
    };
    moments.iter().flat_map(|moment| &moment.segments).map(is_kept).collect()
}

/// Rebuilds the reading held at each moment as a consumer of the document does:
/// the segments of the moment before that begin before the first one listed, then those listed.
fn rebuild(moments: &[MomentOutput]) -> Vec<Vec<HeldSegmentOutput>> {
    let mut readings: Vec<Vec<HeldSegmentOutput>> = Vec::new();
    for moment in moments {
        let mut reading = readings.last().cloned().unwrap_or_default();
        if let Some(first) = moment.segments.first() {
            reading.retain(|segment| segment.start < first.start);
        }
        reading.extend(moment.segments.iter().cloned());
        readings.push(reading);
    }
    readings
}

fn held_segments(segments: &[SegmentReading]) -> Vec<HeldSegmentOutput> {
    segments.iter().map(held_segment).collect()
}

#[test]
fn there_is_a_moment_for_every_slice() {
    let (slices, _, moments) = cadence_moments();
    assert_eq!(moments.len(), slices.len());
}

#[test]
fn each_moment_rebuilds_the_reading_of_the_best_hypothesis_of_its_beam() {
    let (slices, analysis, moments) = cadence_moments();
    let expected: Vec<Vec<HeldSegmentOutput>> =
        Heard::moments(&analysis, &slices, 0.0).map(|heard| held_segments(&heard.held_reading())).collect();
    assert_eq!(rebuild(&moments), expected);
}

#[test]
fn the_last_moment_rebuilds_the_top_reading() {
    let (slices, analysis, moments) = cadence_moments();
    let readings = rebuild(&moments);
    assert_eq!(readings.last().unwrap(), &held_segments(&settled_segments(&analysis, &slices)));
}

#[test]
fn a_moment_lists_only_the_segments_that_changed() {
    let (_, _, moments) = cadence_moments();
    let listed: usize = moments.iter().map(|moment| moment.segments.len()).sum();
    let whole: usize = rebuild(&moments).iter().map(Vec::len).sum();
    assert!(listed < whole);
}

#[test]
fn the_listener_may_hold_a_segment_that_the_top_reading_drops() {
    let (slices, analysis, moments) = revised_moments();
    assert!(kept(&analysis, &slices, &moments).iter().any(|&kept| !kept));
}
