use harmo::pitch::tpc_from_name;
use harmo::rules::chord::bass::arrival::*;
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::Chord;

fn note(name: &str, midi: i32, attacked: bool) -> SliceNote {
    SliceNote {
        voice: 1,
        tpc: tpc_from_name(name).unwrap(),
        midi,
        attacked,
        part: 0,
        melody: false,
        onset_level: 0,
    }
}

fn slice(start: f64, notes: Vec<SliceNote>, metric_level: u8) -> Slice {
    Slice {
        start,
        duration: 0.5,
        notes,
        measure: 0,
        metric_level,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    }
}

/// F over G, then a downbeat where the bass leaps to C under the held F, which falls to E a beat later.
fn suspension(bass: &str, bass_midi: i32) -> Vec<Slice> {
    vec![
        slice(0.0, vec![note("G", 43, true), note("F", 65, true)], 2),
        slice(1.0, vec![note(bass, bass_midi, true), note("F", 65, false)], 4),
        slice(2.0, vec![note(bass, bass_midi, false), note("E", 64, true)], 2),
    ]
}

fn c_major() -> Chord {
    Chord::new(tpc_from_name("C").unwrap(), harmo::theory::chord::Quality::Major)
}

#[test]
fn a_note_held_over_an_arriving_bass_that_resolves_into_its_chord_is_an_arrival_figure() {
    let slices = suspension("C", 48);
    assert!(is_arrival_figure(&slices, 1, &slices[1].notes[1], c_major(), 3));
}

#[test]
fn a_note_held_over_a_bass_outside_the_chord_is_no_arrival_figure() {
    let slices = suspension("D", 50);
    assert!(!is_arrival_figure(&slices, 1, &slices[1].notes[1], c_major(), 3));
}
