//! The detector on a dominant prolonged after a half cadence (`cadence.standing_on_dominant`), against a
//! dominant reached again through a pre-dominant.

use harmo::engine::bass::Bass;
use harmo::engine::model::KeySegment;
use harmo::engine::model::{ChordSegment, Function};
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::readers::cadence::CadenceKind;
use harmo::readers::cadence::detector::*;
use harmo::readers::cadence::reader::Arrival;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::key::Mode;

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

/// Four bars of 4/4 and a downbeat, a slice a beat, with C on top.
fn slices() -> Vec<Slice> {
    let level = |beat: usize| match beat {
        0 => 4,
        2 => 3,
        _ => 2,
    };
    let note = |midi: i32| SliceNote {
        tpc: tpc("C"),
        midi,
        attacked: true,
        part: 0,
        voice: 1,
        melody: false,
        onset_level: 2,
    };
    let slice = |index: usize| Slice {
        start: index as f64,
        duration: 1.0,
        notes: vec![note(48), note(72)],
        measure: index / 4,
        metric_level: level(index % 4),
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    (0..17).map(slice).collect()
}

/// ii6, the dominant of the half cadence on the third downbeat, then `between` on the fourth downbeat,
/// the dominant on its third beat, and the tonic on the fifth downbeat.
fn segments(between: KeySegment) -> [KeySegment; 5] {
    [
        segment(6, "D", Quality::Minor, "F"),
        segment(8, "G", Quality::Major, "G"),
        between,
        segment(14, "G", Quality::Major, "G"),
        segment(16, "C", Quality::Major, "C"),
    ]
}

fn six_four() -> KeySegment {
    segment(12, "C", Quality::Major, "G")
}

fn subdominant() -> KeySegment {
    segment(12, "F", Quality::Major, "F")
}

/// Detects a cadence at segment `index`, on the segments heard up to it and one after, with the half
/// cadence on the third downbeat heard at `heard_at`, or with no half cadence heard.
fn detect_in(between: KeySegment, index: usize, half_heard_at: Option<f64>) -> Option<CadenceKind> {
    let (slices, segments) = (slices(), segments(between));
    let endings: Vec<Arrival> = half_heard_at
        .map(|heard_at| Arrival { slice: 8, kind: CadenceKind::Half, heard_at })
        .into_iter()
        .collect();
    let heard = &segments[..(index + 1).min(segments.len())];
    let moment =
        Moment { segments: heard, index, slices: &slices, heard_until: f64::INFINITY, endings: &endings };
    detect(&moment).map(|judgment| judgment.kind)
}

#[test]
fn a_dominant_after_its_six_four_is_a_half_cadence_when_none_came_before() {
    assert_eq!(detect_in(six_four(), 3, None), Some(CadenceKind::Half));
}

#[test]
fn a_dominant_after_its_six_four_in_a_standing_on_the_dominant_is_no_half_cadence() {
    assert_eq!(detect_in(six_four(), 3, Some(10.0)), None);
}

#[test]
fn a_tonic_after_a_standing_on_the_dominant_is_no_authentic_cadence() {
    assert_eq!(detect_in(six_four(), 4, Some(10.0)), None);
}

#[test]
fn a_tonic_after_a_dominant_reached_through_a_pre_dominant_is_an_authentic_cadence() {
    assert_eq!(detect_in(subdominant(), 4, Some(10.0)), Some(CadenceKind::Pac));
}

#[test]
fn a_half_cadence_not_yet_heard_makes_no_standing_on_the_dominant() {
    assert_eq!(detect_in(six_four(), 4, Some(17.0)), Some(CadenceKind::Pac));
}

#[test]
fn the_tonic_after_a_standing_on_the_dominant_is_traced_to_the_rule() {
    let (slices, segments) = (slices(), segments(six_four()));
    let endings = [Arrival { slice: 8, kind: CadenceKind::Half, heard_at: 10.0 }];
    let moment = Moment {
        segments: &segments,
        index: 4,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &endings,
    };
    assert_eq!(judge(&moment).unwrap_err().rule, "cadence.standing_on_dominant");
}
