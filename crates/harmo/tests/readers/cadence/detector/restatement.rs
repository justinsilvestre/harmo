//! The detector on a dominant followed by a tonic that restates the beginning of a phrase
//! (`cadence.restated_beginning`), against a tonic that brings new music.

use harmo::engine::bass::Bass;
use harmo::engine::model::KeySegment;
use harmo::engine::model::{ChordSegment, Function};
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::readers::cadence::CadenceKind;
use harmo::readers::cadence::detector::*;
use harmo::readers::cadence::reader::arrivals_in;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::key::Mode;

/// The melody of a phrase's beginning, a note a beat, and of other music.
const OPENING: [i32; 4] = [72, 76, 79, 84];
const OTHER: [i32; 4] = [74, 77, 81, 86];
const APPROACH: [i32; 4] = [77, 77, 74, 74];

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

/// A segment of C major that opens on slice `start` with the chord on `root` over `bass`.
fn segment(start: u32, root: &str, quality: Quality, bass: &str) -> KeySegment {
    let bass = Bass { note: Some((36, tpc(bass))), ..Bass::default() };
    let heard = ChordSegment {
        chord: Chord::new(tpc(root), quality),
        start,
        duration: 1.0,
        members_heard: 0,
        bass,
        held_bass: None,
        listening: Default::default(),
    };
    KeySegment { heard, function: Function::diatonic(Key::new(tpc("C"), Mode::Major)) }
}

/// Five bars: a phrase's beginning, two bars of other music, the approach to the dominant, and then `last`.
fn slices(last: [i32; 4]) -> Vec<Slice> {
    slices_of(&[OPENING, OTHER, OTHER, APPROACH, last])
}

/// Bars of 4/4, a slice a beat, each sounding the bar's melody note over a lower voice.
fn slices_of(bars: &[[i32; 4]]) -> Vec<Slice> {
    let level = |beat: usize| match beat {
        0 => 4,
        2 => 3,
        _ => 2,
    };
    let note = |midi: i32| SliceNote {
        tpc: 0,
        midi,
        attacked: true,
        part: 0,
        voice: 1,
        melody: false,
        onset_level: 2,
    };
    // The tonic's third, held under the melody, so that the notes state the tonic wherever it is heard.
    let third = |midi: i32| SliceNote { tpc: tpc("E"), attacked: false, ..note(midi) };
    let slice = |index: usize| {
        let melody = bars[index / 4][index % 4];
        Slice {
            start: index as f64,
            duration: 1.0,
            notes: vec![note(melody - 19), third(melody - 5), note(melody)],
            measure: index / 4,
            metric_level: level(index % 4),
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        }
    };
    (0..4 * bars.len()).map(slice).collect()
}

/// ii6 on the second beat of the fourth bar, the dominant on its third beat, and the tonic on the next
/// downbeat.
fn segments(dominant: Quality) -> [KeySegment; 3] {
    [
        segment(13, "D", Quality::Minor, "F"),
        segment(14, "G", dominant, "G"),
        segment(16, "C", Quality::Major, "C"),
    ]
}

/// Detects a cadence at segment `index` of `segments(dominant)`, with `last` as the last bar and the music
/// heard until `heard_until`.
fn detect_in(last: [i32; 4], (dominant, index): (Quality, usize), heard_until: f64) -> Option<CadenceKind> {
    let slices = slices(last);
    let segments = segments(dominant);
    detect(&Moment { segments: &segments, index, slices: &slices, heard_until, endings: &[] })
        .map(|judgment| judgment.kind)
}

#[test]
fn a_dominant_triad_before_a_tonic_that_restates_a_beginning_is_a_half_cadence() {
    assert_eq!(detect_in(OPENING, (Quality::Major, 1), f64::INFINITY), Some(CadenceKind::Half));
}

#[test]
fn a_dominant_triad_before_a_tonic_with_new_music_is_no_half_cadence() {
    assert_eq!(detect_in(OTHER, (Quality::Major, 1), f64::INFINITY), None);
}

#[test]
fn a_tonic_that_restates_a_beginning_after_a_dominant_triad_is_no_authentic_cadence() {
    assert_eq!(detect_in(OPENING, (Quality::Major, 2), f64::INFINITY), None);
}

#[test]
fn a_tonic_with_new_music_after_a_dominant_triad_is_an_authentic_cadence() {
    assert_eq!(detect_in(OTHER, (Quality::Major, 2), f64::INFINITY), Some(CadenceKind::Pac));
}

#[test]
fn a_dominant_seventh_still_resolves_into_a_tonic_that_restates_a_beginning() {
    assert_eq!(detect_in(OPENING, (Quality::DominantSeventh, 2), f64::INFINITY), Some(CadenceKind::Pac));
}

#[test]
fn the_half_cadence_is_not_heard_before_the_restatement_sounds() {
    assert_eq!(detect_in(OPENING, (Quality::Major, 1), 16.0), None);
}

#[test]
fn the_half_cadence_is_heard_once_two_beats_of_the_restatement_have_sounded() {
    assert_eq!(detect_in(OPENING, (Quality::Major, 1), 18.0), Some(CadenceKind::Half));
}

#[test]
fn the_half_cadence_is_traced_to_the_restated_beginning() {
    let (slices, segments) = (slices(OPENING), segments(Quality::Major));
    let moment =
        Moment { segments: &segments, index: 1, slices: &slices, heard_until: f64::INFINITY, endings: &[] };
    let rules: Vec<&str> = harmo::readers::cadence::trace::trace(&detect(&moment).unwrap(), &slices)
        .iter()
        .map(|f| f.rule)
        .collect();
    assert_eq!(rules, vec!["cadence.half_arrival", "cadence.restated_beginning", "cadence.arrival_meter"]);
}

#[test]
fn a_beginning_that_returned_once_is_known_when_it_returns_again() {
    let approach = [81, 81, 71, 71];
    let phrases = [
        OPENING, OTHER, OTHER, APPROACH, OPENING, OTHER, OTHER, OTHER, OTHER, OTHER, OTHER, approach, OPENING,
    ];
    let after = |bars: u32| {
        segments(Quality::Major)
            .map(|s| KeySegment { heard: ChordSegment { start: s.heard.start + 4 * bars, ..s.heard }, ..s })
    };
    let segments = [after(0), after(8)].concat();
    let halves: Vec<usize> = arrivals_in(&segments, &slices_of(&phrases), 2.0)
        .iter()
        .filter(|arrival| arrival.kind == CadenceKind::Half)
        .map(|arrival| arrival.slice)
        .collect();
    assert_eq!(halves, vec![14, 46]);
}
