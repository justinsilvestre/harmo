//! Hearing one arrival as it stands once the music after it has been heard, for the cadences of the readings offered.

use harmo::engine::bass::Bass;
use harmo::engine::model::{ChordSegment, Function, KeySegment};
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::readers::cadence::CadenceKind;
use harmo::readers::cadence::arrival::{CadencesHeard, Music, hear_arrival};
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

/// Half-note chords of C major in 4/4, one a slice, from the third bar on, each given by the notes it sounds from the bass up.
fn music(chords: &[&[&str]]) -> Vec<Slice> {
    let note = |(index, name): (usize, &&str)| SliceNote {
        tpc: tpc(name),
        midi: 36 + 12 * index as i32 + (tpc(name) * 7).rem_euclid(12),
        attacked: true,
        part: 0,
        voice: index as u16 + 1,
        melody: false,
        onset_level: 4,
    };
    let slice = |(index, names): (usize, &&[&str])| Slice {
        start: index as f64 * 2.0,
        duration: 2.0,
        notes: names.iter().enumerate().map(note).collect(),
        measure: index / 2 + 2,
        metric_level: if index % 2 == 0 { 4 } else { 3 },
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    chords.iter().enumerate().map(slice).collect()
}

/// The chord on `root` in root position, over the slices from `start` on.
fn chord(start: u32, root: &str, quality: Quality) -> KeySegment {
    let heard = ChordSegment {
        chord: Chord::new(tpc(root), quality),
        start,
        duration: 2.0,
        members_heard: 0,
        bass: Bass { note: Some((36, tpc(root))), ..Bass::default() },
        held_bass: None,
        listening: Default::default(),
    };
    KeySegment { heard, function: Function::diatonic(Key::new(tpc("C"), Mode::Major)) }
}

/// The type of the cadence that the last chord of `path` is heard to arrive at.
fn heard(slices: &[Slice], path: &[KeySegment]) -> Option<CadenceKind> {
    let music = Music { slices, first_endings: &[], lag: 2.0 };
    hear_arrival(music, path, &CadencesHeard::default()).0.map(|judgment| judgment.kind)
}

const II: &[&str] = &["D", "A", "F"];
const V: &[&str] = &["G", "D", "B"];
const I: &[&str] = &["C", "G", "E"];
const IV6: &[&str] = &["A", "C", "F"];

fn half_cadence() -> [KeySegment; 2] {
    [chord(1, "D", Quality::Minor), chord(2, "G", Quality::Major)]
}

fn authentic_cadence() -> [KeySegment; 3] {
    [chord(0, "D", Quality::Minor), chord(1, "G", Quality::Major), chord(2, "C", Quality::Major)]
}

#[test]
fn a_dominant_triad_that_goes_on_to_another_chord_is_a_half_cadence() {
    assert_eq!(heard(&music(&[I, II, V, IV6]), &half_cadence()), Some(CadenceKind::Half));
}

#[test]
fn a_dominant_triad_that_the_notes_take_to_its_tonic_is_no_half_cadence() {
    assert_eq!(heard(&music(&[I, II, V, I]), &half_cadence()), None);
}

#[test]
fn a_dominant_triad_that_gains_a_seventh_is_no_half_cadence() {
    assert_eq!(heard(&music(&[I, II, V, &["G", "F", "B"], IV6]), &half_cadence()), None);
}

#[test]
fn a_tonic_after_a_dominant_is_an_authentic_cadence() {
    let kind = heard(&music(&[II, V, I, II]), &authentic_cadence());
    assert!(matches!(kind, Some(CadenceKind::Pac | CadenceKind::Iac)), "{kind:?}");
}

#[test]
fn a_dominant_in_a_single_voice_makes_no_authentic_cadence() {
    assert_eq!(heard(&music(&[II, &["G"], I, II]), &authentic_cadence()), None);
}

#[test]
fn a_chord_that_sounded_under_the_chord_before_arrives_at_no_cadence() {
    let path = [chord(0, "D", Quality::Minor), chord(1, "G", Quality::Major), chord(3, "C", Quality::Major)];
    assert_eq!(heard(&music(&[II, V, I, I, II]), &path), None);
}

#[test]
fn an_authentic_cadence_is_heard_after_the_half_cadence_its_dominant_might_have_made() {
    let slices = music(&[IV6, II, V, I]);
    let path = [half_cadence()[0], half_cadence()[1], chord(3, "C", Quality::Major)];
    // With the tonic not yet sounding, the dominant is heard as the last chord of a half cadence, three quarter notes later.
    let hear = |heard: usize, path: &[KeySegment], before: &CadencesHeard| {
        hear_arrival(Music { slices: &slices[..heard], first_endings: &[], lag: 3.0 }, path, before)
    };
    let (half, told) = hear(3, &path[..2], &CadencesHeard::default());
    assert_eq!(half.map(|judgment| judgment.kind), Some(CadenceKind::Half));
    assert!(hear(4, &path, &told).0.is_some());
}

#[test]
fn a_tonic_that_a_lone_voice_passes_through_arrives_at_no_cadence() {
    assert_eq!(heard(&music(&[II, V, &["C"], &["D"]]), &authentic_cadence()), None);
}

#[test]
fn a_dominant_that_goes_on_sounding_over_a_passing_note_does_not_arrive_again() {
    let slices = music(&[V, &["G", "D", "B", "C"], V, IV6]);
    let path = [chord(1, "D", Quality::Minor), chord(2, "G", Quality::Major)];
    let mut on_a_weak_beat = slices.clone();
    on_a_weak_beat[2].metric_level = 1;
    assert_eq!(heard(&on_a_weak_beat, &path), None);
}

#[test]
fn a_dominant_that_only_sounds_its_root_makes_no_authentic_cadence() {
    assert_eq!(heard(&music(&[II, &["G", "D"], I, II]), &authentic_cadence()), None);
}

/// Broken one note at a time between two voices, as in the finale of Mozart's K. 332, bars 126–127.
#[test]
fn a_dominant_broken_between_two_voices_comes_to_a_tonic_that_lasts_alone() {
    let mut slices = music(&[II, &["G"], &["C"], &["C"]]);
    let upper = |mut slice: Slice, name: &str, start: f64| {
        (slice.start, slice.duration) = (start, 1.0);
        slice.notes[0] = SliceNote { tpc: tpc(name), midi: 71, voice: 2, ..slice.notes[0] };
        slice
    };
    let third = upper(slices[1].clone(), "B", 3.0);
    slices[1].duration = 1.0;
    slices.insert(2, third);
    let path = [
        chord(0, "D", Quality::Minor),
        chord(1, "G", Quality::DominantSeventh),
        chord(3, "C", Quality::Major),
    ];
    assert_eq!(heard(&slices, &path), Some(CadenceKind::Pac));
}
