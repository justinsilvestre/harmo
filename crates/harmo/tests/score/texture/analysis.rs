use harmo::score::slicing::{Slice, SliceNote};
use harmo::score::texture::{TextureAnalysis, Why};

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
        crossed: vec![],
    };
    pitches.iter().enumerate().map(slice).collect()
}

/// Returns the pitches found besides those sounding at slice `at`, once slice `report` has sounded.
fn implied(slices: &[Slice], (at, report): (usize, usize)) -> Vec<i32> {
    let analysis = TextureAnalysis::new(slices);
    let found = analysis.notes_at(slices, at, report);
    found.iter().filter(|h| matches!(h.why, Why::ImpliedVoice { .. })).map(|h| h.note.midi).collect()
}

/// An Alberti bass, C G E G twice and C.
const ALBERTI: [i32; 9] = [48, 55, 52, 55, 48, 55, 52, 55, 48];

#[test]
fn an_alberti_bass_holds_its_c_once_its_pattern_comes_round_again() {
    assert_eq!(implied(&line(&ALBERTI), (2, 5)), vec![48]);
}

#[test]
fn a_note_is_not_found_past_its_end_before_its_pattern_comes_round_again() {
    assert_eq!(implied(&line(&ALBERTI), (2, 4)), Vec::<i32>::new());
}

#[test]
fn a_line_that_moves_by_step_implies_no_voice() {
    assert_eq!(implied(&line(&[60, 64, 65, 64, 60]), (2, 4)), Vec::<i32>::new());
}

#[test]
fn a_line_struck_with_new_notes_in_another_line_implies_no_voice() {
    let mut slices = line(&ALBERTI);
    for (i, slice) in slices.iter_mut().enumerate() {
        slice.notes.push(note(72 + 2 * i as i32, true, 2));
    }
    assert_eq!(implied(&slices, (2, 4)), Vec::<i32>::new());
}

/// A figure whose bass leaps up from G3 to C4 and strikes nothing lower until E3: G3 C4 G4 E4 G4 C4 E3 G3 C4.
const RISING: [i32; 9] = [55, 60, 67, 64, 67, 60, 52, 55, 60];

#[test]
fn a_turn_begun_above_the_bass_ends_its_turn_where_the_line_strikes_below_it_before_coming_back() {
    assert!(!implied(&line(&RISING), (6, 8)).contains(&55));
}

/// A figure D4 F#4 A4 F#4 D4 F#4: the turn on F#4 lies inside the turn on D4.
const INNER: [i32; 6] = [62, 66, 69, 66, 62, 66];

#[test]
fn a_turn_inside_the_bass_turn_ends_nothing() {
    assert!(implied(&line(&INNER), (3, 5)).contains(&62));
}
