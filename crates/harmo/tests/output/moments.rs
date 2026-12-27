use harmo::engine::path::SegmentReading;
use harmo::engine::ruleset::Overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::engine::test_layers::slice_of;
use harmo::offers::config::OfferConfig;
use harmo::offers::main_line::{LineChord, MainLine, spans_of};
use harmo::output::moments::*;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::Slice;
use harmo::score::slicing::slice_score;
use std::path::Path;

/// The main line of the cadence fixture after each slice, and the moments described from it.
fn cadence_moments() -> (Vec<Vec<LineChord>>, Vec<MomentOutput>) {
    let score = read_score(Path::new("../../tests/fixtures/cadence.musicxml")).unwrap();
    moments_of(slice_score(&score))
}

/// The same of A minor, C, D7, G, in which the listener first hears a chord in a key that the main line gives up.
fn revised_moments() -> (Vec<Vec<LineChord>>, Vec<MomentOutput>) {
    let a_minor = [("A", 45), ("C", 64), ("E", 69)];
    let c = [("C", 48), ("E", 64), ("G", 67)];
    let d7 = [("D", 50), ("F#", 66), ("A", 69), ("C", 72)];
    let g = [("G", 43), ("B", 62), ("D", 67)];
    let chords: [&[(&str, i32)]; 4] = [&a_minor, &c, &d7, &g];
    moments_of(chords.iter().enumerate().map(|(i, chord)| slice_of(i as f64, chord)).collect())
}

fn moments_of(slices: Vec<Slice>) -> (Vec<Vec<LineChord>>, Vec<MomentOutput>) {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default();
    let analysis = analyze(&slices, &rules, &config.engine);
    let line = MainLine::of(&analysis, &slices, &config);
    let lines = (0..slices.len()).map(|at| line.after(at)).collect();
    (lines, moments_output(&line, &slices))
}

/// For each listed segment, whether the main line keeps it to the end.
fn kept(lines: &[Vec<LineChord>], moments: &[MomentOutput]) -> Vec<bool> {
    let top = held_segments(&spans_of(lines.last().unwrap()));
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
    let (lines, moments) = cadence_moments();
    assert_eq!(moments.len(), lines.len());
}

#[test]
fn each_moment_rebuilds_the_main_line_as_it_stood_then() {
    let (lines, moments) = cadence_moments();
    let expected: Vec<Vec<HeldSegmentOutput>> =
        lines.iter().map(|line| held_segments(&spans_of(line))).collect();
    assert_eq!(rebuild(&moments), expected);
}

#[test]
fn a_moment_lists_only_the_segments_that_changed() {
    let (_, moments) = cadence_moments();
    let listed: usize = moments.iter().map(|moment| moment.segments.len()).sum();
    let whole: usize = rebuild(&moments).iter().map(Vec::len).sum();
    assert!(listed < whole);
}

#[test]
fn the_line_may_have_a_segment_for_a_time_that_it_then_drops() {
    let (lines, moments) = revised_moments();
    assert!(kept(&lines, &moments).iter().any(|&kept| !kept));
}
