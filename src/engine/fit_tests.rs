use super::*;
use crate::pitch::tpc_from_name;
use crate::score::slicing::SliceNote;
use crate::theory::chord::Quality;

/// A slice of one quarter note on a downbeat whose notes, named and in MIDI numbers, are all struck.
fn struck(notes: &[(&str, i32)]) -> Slice {
    let note = |&(name, midi): &(&str, i32)| SliceNote {
        tpc: tpc_from_name(name).unwrap(),
        midi,
        attacked: true,
        onset_level: 3,
        part: 0,
        melody: false,
    };
    Slice {
        start: 0.0,
        duration: 1.0,
        notes: notes.iter().map(note).collect(),
        measure: 0,
        metric_level: 3,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
    }
}

fn triad(root: &str) -> Chord {
    Chord::new(tpc_from_name(root).unwrap(), Quality::Major)
}

fn c_major_triad() -> [Slice; 1] {
    [struck(&[("C", 48), ("E", 64), ("G", 67)])]
}

#[test]
fn a_struck_triad_fits_its_own_chord() {
    assert!(chord_fits(&c_major_triad(), 0, triad("C"), true, 3));
}

#[test]
fn a_bass_struck_on_the_downbeat_contradicts_a_chord_it_is_not_a_member_of() {
    assert!(!chord_fits(&c_major_triad(), 0, triad("G"), true, 1));
}

#[test]
fn music_in_c_major_fits_c_major_better_than_f_sharp_major() {
    let weights = [1.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0];
    let memory = PitchMemory {
        weights,
        heard_before: [false; 12],
        last_ended: [f64::NEG_INFINITY; 12],
        opening_minor_tonic: None,
    };
    let fits = KeyFits::of(&memory);
    let key = |name: &str| Key::new(tpc_from_name(name).unwrap(), Mode::Major);
    assert!(fits.shortfall(key("C")) < fits.shortfall(key("F#")));
}
