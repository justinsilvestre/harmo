//! The detector on a dominant followed by a tonic that sounds only as a single voice
//! (`cadence.lone_arrival`).

use harmo::engine::bass::Bass;
use harmo::engine::model::KeySegment;
use harmo::engine::model::{ChordSegment, Function};
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::readers::Finding;
use harmo::readers::cadence::CadenceKind;
use harmo::readers::cadence::detector::*;
use harmo::readers::cadence::judgment::Judgment;
use harmo::readers::cadence::rules::LONE_ARRIVAL;
use harmo::readers::cadence::trace::trace;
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

/// ii6, the dominant (a triad or a seventh chord) and the tonic.
fn cadence(dominant: Quality) -> [KeySegment; 3] {
    [
        segment(0, "D", Quality::Minor, "F"),
        segment(1, "G", dominant, "G"),
        segment(2, "C", Quality::Major, "C"),
    ]
}

/// Three slices a beat long, the last on a downbeat, each sounding a bass and a melody note except the
/// last, which sounds the melody's C alone.
fn slices() -> Vec<Slice> {
    let note = |name: &str, midi: i32, level: u8| SliceNote {
        tpc: tpc(name),
        midi,
        attacked: true,
        part: 0,
        voice: 1,
        melody: false,
        onset_level: level,
    };
    let slice = |index: usize, level: u8, notes: Vec<SliceNote>| Slice {
        start: index as f64,
        duration: 1.0,
        notes,
        measure: 0,
        metric_level: level,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    vec![
        slice(0, 2, vec![note("F", 41, 2), note("D", 74, 2)]),
        slice(1, 4, vec![note("G", 43, 4), note("D", 74, 4)]),
        slice(2, 4, vec![note("C", 72, 4)]),
    ]
}

fn judge_at(segments: &[KeySegment], index: usize) -> Result<Judgment, Finding> {
    let slices = slices();
    judge(&Moment { segments, index, slices: &slices, heard_until: f64::INFINITY, endings: &[] })
}

#[test]
fn a_lone_tonic_after_a_dominant_triad_completes_no_cadence() {
    let finding = judge_at(&cadence(Quality::Major), 2).unwrap_err();
    assert_eq!(finding.rule, LONE_ARRIVAL.id);
}

#[test]
fn a_lone_tonic_after_a_dominant_seventh_completes_a_cadence() {
    let kind = judge_at(&cadence(Quality::DominantSeventh), 2).map(|judgment| judgment.kind);
    assert_eq!(kind, Ok(CadenceKind::Pac));
}

#[test]
fn a_dominant_triad_before_a_lone_tonic_is_a_half_cadence() {
    let kind = judge_at(&cadence(Quality::Major), 1).map(|judgment| judgment.kind);
    assert_eq!(kind, Ok(CadenceKind::Half));
}

#[test]
fn the_half_cadence_before_a_lone_tonic_names_the_rule() {
    let judgment = judge_at(&cadence(Quality::Major), 1).unwrap();
    let rules: Vec<&str> = trace(&judgment, &slices()).iter().map(|finding| finding.rule).collect();
    assert!(rules.contains(&LONE_ARRIVAL.id));
}
