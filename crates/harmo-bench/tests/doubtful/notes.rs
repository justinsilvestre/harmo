use harmo::offers::evidence::notes::sounds_together;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::{Chord, Quality};
use harmo_bench::doubtful::notes::{HeardIn, heard_in, level_outside, outside};

/// Slices of a quarter note each, all on beats, with the notes named struck there.
fn quarters(notes: &[&[&str]]) -> Vec<Slice> {
    let note = |name: &&str| SliceNote {
        tpc: tpc_from_name(name).unwrap(),
        midi: 60,
        attacked: true,
        onset_level: 2,
        part: 0,
        voice: 1,
        melody: false,
    };
    let slice = |(at, notes): (usize, &&[&str])| Slice {
        start: at as f64,
        duration: 1.0,
        notes: notes.iter().map(note).collect(),
        measure: 0,
        metric_level: 2,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    notes.iter().enumerate().map(slice).collect()
}

fn c_major() -> Chord {
    Chord::new(tpc_from_name("C").unwrap(), Quality::Major)
}

#[test]
fn a_chord_is_heard_at_the_moment_without_its_perfect_fifth() {
    assert_eq!(heard_in(&quarters(&[&["C", "E"]]), 0, c_major()), HeardIn::Moment);
}

#[test]
fn a_chord_whose_third_sounds_a_beat_later_is_heard_in_its_span() {
    assert_eq!(heard_in(&quarters(&[&["C", "G"], &["E"]]), 0, c_major()), HeardIn::Span);
}

#[test]
fn a_root_and_a_third_in_different_slices_do_not_sound_together() {
    assert!(!sounds_together(&quarters(&[&["C", "G"], &["E"]]), (0, 1), c_major()));
}

#[test]
fn notes_outside_a_chord_are_counted_by_pitch_class() {
    assert_eq!(outside(&quarters(&[&["C", "D", "D", "F"]])[0], c_major()), 2);
}

#[test]
fn a_chord_that_holds_every_note_has_none_struck_outside_it() {
    assert_eq!(level_outside(&quarters(&[&["C", "E"]])[0], c_major()), 0);
}
