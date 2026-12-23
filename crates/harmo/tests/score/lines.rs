use harmo::score::lines::*;
use harmo::score::slicing::{Slice, SliceNote};

fn note(midi: i32, attacked: bool, voice: u16) -> SliceNote {
    SliceNote { tpc: 0, midi, attacked, onset_level: 0, part: 0, voice, melody: false }
}

fn slice(start: f64, notes: Vec<SliceNote>) -> Slice {
    Slice {
        start,
        duration: 1.0,
        notes,
        measure: 0,
        metric_level: 0,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    }
}

/// A lower voice holding C under an upper voice moving E, F, G, one beat each.
fn two_voices() -> Vec<Slice> {
    vec![
        slice(0.0, vec![note(48, true, 2), note(64, true, 1)]),
        slice(1.0, vec![note(48, false, 2), note(65, true, 1)]),
        slice(2.0, vec![note(48, false, 2), note(67, true, 1)]),
    ]
}

#[test]
fn the_previous_note_is_the_one_before_in_the_same_voice() {
    let slices = two_voices();
    assert_eq!(previous_in_line(&slices, 1, &slices[1].notes[1]), Adjacent::Note { slice: 0, index: 1 });
}

#[test]
fn the_next_note_is_the_one_struck_as_the_note_stops() {
    let slices = two_voices();
    assert_eq!(next_in_line(&slices, 1, &slices[1].notes[1], 4.0), Adjacent::Note { slice: 2, index: 1 });
}

#[test]
fn a_held_note_is_approached_by_the_note_before_its_onset() {
    let slices = two_voices();
    assert_eq!(previous_in_line(&slices, 2, &slices[2].notes[0]), Adjacent::Silence);
}

#[test]
fn a_note_that_outlasts_the_time_asked_about_is_left_beyond_it() {
    let slices = two_voices();
    assert_eq!(next_in_line(&slices, 1, &slices[1].notes[0], 2.0), Adjacent::Beyond);
}

#[test]
fn a_note_still_sounding_at_the_end_of_the_piece_is_left_by_silence() {
    let slices = two_voices();
    assert_eq!(next_in_line(&slices, 1, &slices[1].notes[0], 9.0), Adjacent::Silence);
}

#[test]
fn a_note_after_a_rest_in_its_voice_is_approached_by_silence() {
    let slices = vec![
        slice(0.0, vec![note(48, true, 2), note(64, true, 1)]),
        slice(1.0, vec![note(48, false, 2)]),
        slice(2.0, vec![note(48, false, 2), note(65, true, 1)]),
    ];
    assert_eq!(previous_in_line(&slices, 2, &slices[2].notes[1]), Adjacent::Silence);
}

#[test]
fn a_note_struck_again_is_approached_by_its_own_pitch() {
    let slices = vec![slice(0.0, vec![note(64, true, 1)]), slice(1.0, vec![note(64, true, 1)])];
    assert_eq!(previous_in_line(&slices, 1, &slices[1].notes[0]), Adjacent::Note { slice: 0, index: 0 });
}

#[test]
fn where_a_voice_sounds_two_notes_the_nearer_in_pitch_comes_before() {
    let slices =
        vec![slice(0.0, vec![note(60, true, 1), note(67, true, 1)]), slice(1.0, vec![note(65, true, 1)])];
    assert_eq!(previous_in_line(&slices, 1, &slices[1].notes[0]), Adjacent::Note { slice: 0, index: 1 });
}

#[test]
fn a_later_ending_is_approached_by_the_music_before_the_first_ending() {
    let mut slices = vec![
        slice(0.0, vec![note(62, true, 1)]),
        slice(1.0, vec![note(71, true, 1)]),
        slice(2.0, vec![note(64, true, 1)]),
    ];
    slices[2].replaces_ending = Some(1);
    assert_eq!(previous_in_line(&slices, 2, &slices[2].notes[0]), Adjacent::Note { slice: 0, index: 0 });
}
