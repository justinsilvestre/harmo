use harmo::pitch::tpc_from_name;
use harmo::rules::function::arrival::*;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::{Chord, Quality};

/// Returns a slice sounding the named notes, lowest first, struck unless marked `held`.
fn slice_of(names: &[&str], held_bass: bool) -> Slice {
    let notes = names
        .iter()
        .enumerate()
        .map(|(index, name)| SliceNote {
            voice: 1,
            tpc: tpc_from_name(name).unwrap(),
            midi: 40 + 5 * index as i32,
            attacked: !(held_bass && index == 0),
            onset_level: 4,
            part: (names.len() - index) as u16,
            melody: false,
        })
        .collect();
    Slice {
        start: 0.0,
        duration: 1.0,
        notes,
        measure: 0,
        metric_level: 4,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    }
}

fn a_major() -> Chord {
    Chord::new(tpc_from_name("A").unwrap(), Quality::Major)
}

#[test]
fn a_complete_submediant_over_its_root_contradicts_the_tonic() {
    assert!(contradicts(&slice_of(&["F#", "A", "C#", "F#"], false), a_major()));
}

#[test]
fn the_tonic_triad_does_not_contradict_the_tonic() {
    assert!(!contradicts(&slice_of(&["A", "E", "A", "C#"], false), a_major()));
}

#[test]
fn a_submediant_sixth_over_the_tonic_does_not_contradict_it() {
    assert!(!contradicts(&slice_of(&["A", "C#", "F#", "A"], false), a_major()));
}

#[test]
fn a_held_bass_does_not_contradict_the_chord_above_it() {
    assert!(!contradicts(&slice_of(&["F#", "A", "C#", "F#"], true), a_major()));
}

#[test]
fn a_bass_appoggiatura_under_an_incomplete_chord_does_not_contradict_it() {
    assert!(!contradicts(&slice_of(&["B", "A", "C#"], false), a_major()));
}
