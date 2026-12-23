use harmo::engine::chord::hooks::ChordSliceContext;
use harmo::engine::model::HeldBass;
use harmo::pitch::tpc_from_name;
use harmo::rules::chord::pedal::*;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::{Chord, Quality};

const TEST: PedalTest = PedalTest { discount: 1.0, from_chord_tone: true, root_test: true };

fn note(name: &str, midi: i32) -> SliceNote {
    SliceNote {
        voice: 1,
        tpc: tpc_from_name(name).unwrap(),
        midi,
        attacked: true,
        part: 0,
        melody: false,
        onset_level: 0,
    }
}

/// A dominant seventh on F (A, E-flat, F) over a held B-flat.
fn slices() -> Vec<Slice> {
    let notes = vec![note("Bb", 34), note("A", 57), note("Eb", 63), note("F", 65)];
    vec![Slice {
        start: 0.0,
        duration: 1.0,
        notes,
        measure: 0,
        metric_level: 0,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    }]
}

fn held(began_as_chord_tone: bool) -> Option<HeldBass> {
    Some(HeldBass { midi: 34, tpc: tpc_from_name("Bb").unwrap(), began_as_chord_tone })
}

fn is_pedal(chord: Chord, held_bass: Option<HeldBass>, test: PedalTest) -> bool {
    let slices = slices();
    let context = ChordSliceContext::at(&slices, 0, chord, false).over(held_bass);
    test.is_pedal_note(&context, &slices[0].notes[0])
}

fn chord(root: &str, quality: Quality) -> Chord {
    Chord::new(tpc_from_name(root).unwrap(), quality)
}

#[test]
fn a_held_bass_outside_the_chord_is_a_pedal() {
    assert!(is_pedal(chord("F", Quality::DominantSeventh), held(true), TEST));
}

#[test]
fn a_held_root_under_its_upper_notes_is_not_a_pedal() {
    assert!(!is_pedal(chord("D", Quality::Diminished), held(true), TEST));
}

#[test]
fn a_held_root_under_its_upper_notes_is_a_pedal_without_the_root_test() {
    let test = PedalTest { root_test: false, ..TEST };
    assert!(is_pedal(chord("D", Quality::Diminished), held(true), test));
}

#[test]
fn a_held_bass_inside_the_chord_is_not_set_aside() {
    assert!(!is_pedal(chord("Bb", Quality::MajorSeventh), held(true), TEST));
}

#[test]
fn a_bass_that_was_not_held_is_not_a_pedal() {
    assert!(!is_pedal(chord("F", Quality::DominantSeventh), None, TEST));
}

#[test]
fn a_held_bass_that_began_outside_a_chord_is_not_a_pedal_when_the_test_asks() {
    assert!(!is_pedal(chord("F", Quality::DominantSeventh), held(false), TEST));
}

#[test]
fn a_held_bass_that_began_outside_a_chord_is_a_pedal_when_the_test_does_not_ask() {
    let test = PedalTest { from_chord_tone: false, ..TEST };
    assert!(is_pedal(chord("F", Quality::DominantSeventh), held(false), test));
}
