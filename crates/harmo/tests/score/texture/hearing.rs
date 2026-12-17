use harmo::score::slicing::{Slice, SliceNote};
use harmo::score::texture::{Hearing, Variant, Why};

/// The spelling of each white-key pitch class in C major, on the line of fifths.
fn tpc_of(midi: i32) -> i32 {
    [0, 7, 2, -3, 4, -1, 6, 1, 8, 3, -2, 5][midi.rem_euclid(12) as usize]
}

fn note(midi: i32, attacked: bool, voice: u16) -> SliceNote {
    SliceNote { tpc: tpc_of(midi), midi, attacked, onset_level: 0, part: 0, voice, melody: false }
}

/// One line playing `pitches` a beat each, alone.
fn line(pitches: &[i32]) -> Vec<Slice> {
    let slice = |(i, &midi): (usize, &i32)| Slice {
        start: i as f64,
        duration: 1.0,
        notes: vec![note(midi, true, 1)],
        measure: 0,
        metric_level: 0,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
    };
    pitches.iter().enumerate().map(slice).collect()
}

/// Returns the pitches heard besides those sounding at slice `at`, once slice `report` has sounded.
fn implied(slices: &[Slice], variant: Variant, (at, report): (usize, usize)) -> Vec<i32> {
    let hearing = Hearing::new(slices, variant);
    let heard = hearing.heard_at(slices, at, report);
    heard.iter().filter(|h| matches!(h.why, Why::ImpliedVoice { .. })).map(|h| h.note.midi).collect()
}

const ALBERTI: [i32; 5] = [48, 55, 52, 55, 48];

#[test]
fn an_alberti_bass_holds_its_c_and_its_g_until_each_comes_back() {
    assert_eq!(implied(&line(&ALBERTI), Variant::ReturnOrLower, (2, 4)), vec![48, 55]);
}

#[test]
fn a_note_is_not_heard_past_its_end_before_its_return_has_sounded() {
    assert_eq!(implied(&line(&ALBERTI), Variant::ReturnOrLower, (2, 3)), vec![55]);
}

#[test]
fn a_line_that_moves_by_step_implies_no_voice() {
    assert_eq!(implied(&line(&[60, 64, 65, 64, 60]), Variant::ReturnOrLower, (2, 4)), Vec::<i32>::new());
}

#[test]
fn a_line_struck_with_new_notes_in_another_line_implies_no_voice() {
    let mut slices = line(&ALBERTI);
    for (i, slice) in slices.iter_mut().enumerate() {
        slice.notes.push(note(72 + 2 * i as i32, true, 2));
    }
    assert_eq!(implied(&slices, Variant::ReturnOrLower, (2, 4)), Vec::<i32>::new());
}

/// A figure whose bass leaps up from C3 to E3, to no note within a step of the turn before: C3 G3 C4, E3 B3 E4, E3.
const RISING: [i32; 7] = [48, 55, 60, 52, 59, 64, 52];

#[test]
fn the_top_of_a_turn_is_heard_into_the_next_where_the_bass_leaps_up() {
    assert!(implied(&line(&RISING), Variant::ReturnOrLower, (3, 6)).contains(&60));
}

#[test]
fn a_turn_heard_to_begin_above_the_one_before_ends_it_under_the_variant() {
    assert!(!implied(&line(&RISING), Variant::RiseEndsTurn, (3, 6)).contains(&60));
}
