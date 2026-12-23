use super::{Spec, chord, hear_through, slices};
use harmo::rules::chord::condition::Ruled;
use harmo::theory::chord::Quality;

const C_MAJOR: [Spec; 3] = [("C", 48, 1, true), ("E", 64, 2, true), ("G", 67, 3, true)];

fn held(spec: &[Spec]) -> Vec<Spec> {
    spec.iter().map(|&(name, midi, voice, _)| (name, midi, voice, false)).collect()
}

#[test]
fn a_note_held_into_the_chord_and_left_by_leap_rules_it_out() {
    let after = [held(&C_MAJOR), vec![("C", 84, 4, true)]].concat();
    let slices = slices(&[
        (0.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true), ("F", 77, 4, true)]),
        (1.0, &[C_MAJOR.as_slice(), &[("F", 77, 4, false)]].concat()),
        (2.0, &after),
    ]);
    assert_eq!(hear_through(&slices, chord("C", Quality::Major), 1, 1), Err(Ruled::NoKind));
}

#[test]
fn a_note_left_past_the_look_ahead_is_held_as_of_a_kind_not_yet_shown() {
    let slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("F", 77, 4, true)]].concat()),
        (3.0, &[held(&C_MAJOR).as_slice(), &[("C", 84, 4, true)]].concat()),
    ]);
    let heard = hear_through(&slices, chord("C", Quality::Major), 0, 0).unwrap();
    assert_eq!(heard.unresolved().count(), 1);
}

#[test]
fn a_note_held_as_not_yet_shown_is_judged_once_its_leaving_is_heard() {
    let slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("F", 77, 4, true)]].concat()),
        (1.5, &[("C", 48, 1, false), ("E", 64, 2, false), ("G", 67, 3, true), ("F", 77, 4, false)]),
        (3.0, &[held(&C_MAJOR).as_slice(), &[("C", 84, 4, true)]].concat()),
    ]);
    assert_eq!(hear_through(&slices, chord("C", Quality::Major), 0, 1), Err(Ruled::NoKind));
}

#[test]
fn a_free_anticipation_whose_line_moves_on_while_the_chord_goes_on_rules_it_out() {
    let slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("C", 72, 4, true)]].concat()),
        (0.5, &[held(&C_MAJOR).as_slice(), &[("A", 81, 4, true)]].concat()),
        (1.0, &[held(&C_MAJOR).as_slice(), &[("E", 76, 4, true)]].concat()),
    ]);
    assert_eq!(hear_through(&slices, chord("C", Quality::Major), 0, 2), Err(Ruled::UnansweredAnticipation));
}

/// D major's F♯ and A held over a bass of eighth notes.
fn bass_under_d_major(bass: [(&'static str, i32); 5]) -> Vec<harmo::score::slicing::Slice> {
    let beats: Vec<[Spec; 3]> = (0..5)
        .map(|i| [(bass[i].0, bass[i].1, 1, true), ("F#", 66, 2, i == 0), ("A", 69, 3, i == 0)])
        .collect();
    let at: Vec<(f64, &[Spec])> =
        beats.iter().enumerate().map(|(i, notes)| (i as f64 * 0.5, notes.as_slice())).collect();
    slices(&at)
}

#[test]
fn a_note_that_passes_in_a_voice_its_line_implies_leaves_the_chord_going_on() {
    // Beethoven, op. 18/5/iii, m. 20: the E3 passes from D3 to F♯3 between the A3s.
    let slices = bass_under_d_major([("D", 50), ("A", 57), ("E", 52), ("A", 57), ("F#", 54)]);
    assert!(hear_through(&slices, chord("D", Quality::Major), 0, 4).is_ok());
}

#[test]
fn a_chord_not_yet_stated_does_not_go_on_through_a_voice_the_line_implies() {
    // The same bass before D major's third, F♯, has sounded.
    let mut slices = bass_under_d_major([("D", 50), ("A", 57), ("E", 52), ("A", 57), ("F#", 54)]);
    slices.iter_mut().for_each(|slice| slice.notes.retain(|note| note.midi != 66));
    let heard = hear_through(&slices, chord("D", Quality::Major), 0, 4);
    assert_eq!(heard, Err(Ruled::UnansweredAnticipation));
}

#[test]
fn a_note_left_by_leap_whose_line_does_not_come_back_by_step_rules_the_chord_out() {
    let slices = bass_under_d_major([("D", 50), ("A", 57), ("E", 52), ("A", 57), ("A", 45)]);
    let heard = hear_through(&slices, chord("D", Quality::Major), 0, 4);
    assert_eq!(heard, Err(Ruled::UnansweredAnticipation));
}

#[test]
fn a_note_whose_line_arpeggiates_a_triad_that_has_it_rules_the_chord_out() {
    // C–A–E–G over C major: the leaps are those of A minor.
    let slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("C", 72, 4, true)]].concat()),
        (0.5, &[held(&C_MAJOR).as_slice(), &[("A", 81, 4, true)]].concat()),
        (1.0, &[held(&C_MAJOR).as_slice(), &[("E", 76, 4, true)]].concat()),
        (1.5, &[held(&C_MAJOR).as_slice(), &[("G", 79, 4, true)]].concat()),
    ]);
    assert_eq!(hear_through(&slices, chord("C", Quality::Major), 0, 3), Err(Ruled::UnansweredAnticipation));
}

#[test]
fn a_note_that_sounds_to_the_last_slice_heard_is_held_as_of_a_kind_not_yet_shown() {
    let slices =
        slices(&[(0.0, &C_MAJOR), (1.0, &[held(&C_MAJOR).as_slice(), &[("F", 77, 4, true)]].concat())]);
    let heard = hear_through(&slices, chord("C", Quality::Major), 0, 1).unwrap();
    assert_eq!(heard.unresolved().count(), 1);
}

#[test]
fn a_note_whose_line_stops_on_it_leaves_the_chord_in_play() {
    let slices = slices(&[
        (0.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true), ("F", 77, 4, true)]),
        (1.0, &[C_MAJOR.as_slice(), &[("F", 77, 4, false)]].concat()),
        (2.0, &held(&C_MAJOR)),
        (3.0, &C_MAJOR),
    ]);
    assert!(hear_through(&slices, chord("C", Quality::Major), 1, 2).is_ok());
}

/// The slices of a B struck again above the bass, a member of the E major triad where it began, under a chord that
/// lacks it.
fn struck_again_over_e_major() -> Vec<harmo::score::slicing::Slice> {
    slices(&[
        (0.0, &[("E", 40, 1, true), ("G#", 56, 2, true), ("B", 59, 3, true)]),
        (1.0, &[("E", 40, 1, true), ("C#", 61, 2, true), ("A#", 70, 4, true), ("B", 59, 3, true)]),
        (1.5, &[("E", 40, 1, false), ("C#", 61, 2, false), ("A#", 70, 4, false), ("B", 59, 3, true)]),
        (2.0, &[("E", 40, 1, true), ("G#", 56, 2, true), ("B", 59, 3, true)]),
    ])
}

#[test]
fn a_note_struck_again_above_the_bass_from_a_triad_it_began_in_is_a_pedal_point() {
    let slices = struck_again_over_e_major();
    assert!(hear_through(&slices, chord("A#", Quality::Diminished), 1, 2).is_ok());
}

#[test]
fn a_note_struck_again_that_began_outside_any_triad_rules_the_chord_out() {
    let slices = slices(&[
        (0.0, &[("E", 40, 1, true), ("B", 59, 3, true)]),
        (1.0, &[("E", 40, 1, true), ("C#", 61, 2, true), ("A#", 70, 4, true), ("B", 59, 3, true)]),
        (1.5, &[("E", 40, 1, false), ("C#", 61, 2, false), ("A#", 70, 4, false), ("B", 59, 3, true)]),
        (2.0, &[("E", 40, 1, true), ("G#", 56, 2, true), ("B", 59, 3, true)]),
    ]);
    assert_eq!(hear_through(&slices, chord("A#", Quality::Diminished), 1, 2), Err(Ruled::NoKind));
}

/// Hears C major over a line that moves from G by step to each of `line` in turn, a beat apart.
fn heard_over_line(
    line: &[(&'static str, i32)],
) -> Result<harmo::engine::chord::listening::ChordListening, Ruled> {
    let lower = [("C", 48, 1, false), ("E", 64, 2, false)];
    let mut specs: Vec<(f64, Vec<Spec>)> = vec![(0.0, C_MAJOR.to_vec())];
    for (beat, &(name, midi)) in line.iter().enumerate() {
        specs.push(((beat + 1) as f64, [lower.as_slice(), &[(name, midi, 3, true)]].concat()));
    }
    let specs: Vec<(f64, &[Spec])> = specs.iter().map(|(at, notes)| (*at, notes.as_slice())).collect();
    hear_through(&slices(&specs), chord("C", Quality::Major), 0, line.len())
}

#[test]
fn two_passing_tones_filling_a_fourth_leave_the_chord_going_on() {
    assert!(heard_over_line(&[("A", 69), ("B", 71), ("C", 72)]).is_ok());
}

#[test]
fn a_passing_tone_that_moves_to_a_neighbor_tone_leaves_the_chord_going_on() {
    assert!(heard_over_line(&[("A", 69), ("Bb", 70), ("A", 69), ("G", 67)]).is_ok());
}

#[test]
fn a_nonchord_tone_that_moves_to_a_note_of_no_kind_rules_the_chord_out() {
    assert!(heard_over_line(&[("A", 69), ("D", 74), ("G", 67)]).is_err());
}

#[test]
fn an_escape_tone_that_leaps_to_another_note_outside_the_chord_rules_it_out() {
    assert_eq!(heard_over_line(&[("A", 69), ("F", 65), ("E", 64)]), Err(Ruled::NoKind));
}

#[test]
fn an_escape_tone_that_leaps_to_a_member_leaves_the_chord_going_on() {
    assert!(heard_over_line(&[("A", 69), ("E", 64), ("F", 65), ("E", 64)]).is_ok());
}

#[test]
fn a_neighbor_group_leaves_the_chord_going_on() {
    assert!(heard_over_line(&[("A", 69), ("F", 65), ("G", 67)]).is_ok());
}

#[test]
fn a_note_outside_the_chord_entering_a_bare_line_from_a_rest_of_every_voice_rules_it_out() {
    let slices = slices(&[
        (0.0, &[("C", 60, 1, true)]),
        (1.0, &[("E", 64, 1, true)]),
        (2.0, &[]),
        (3.0, &[("F", 65, 1, true)]),
        (4.0, &[("E", 64, 1, true)]),
    ]);
    assert_eq!(hear_through(&slices, chord("C", Quality::Major), 0, 3), Err(Ruled::NoKind));
}

#[test]
fn a_note_outside_the_chord_entering_a_line_while_another_voice_sounds_on_is_an_appoggiatura() {
    let slices = slices(&[
        (0.0, &[("C", 48, 2, true), ("C", 60, 1, true)]),
        (1.0, &[("C", 48, 2, false), ("E", 64, 1, true)]),
        (2.0, &[("C", 48, 2, false)]),
        (3.0, &[("C", 48, 2, false), ("F", 65, 1, true)]),
        (4.0, &[("C", 48, 2, false), ("E", 64, 1, true)]),
    ]);
    assert!(hear_through(&slices, chord("C", Quality::Major), 0, 4).is_ok());
}

#[test]
fn a_note_outside_the_chord_stopping_a_bare_line_at_a_rest_of_every_voice_rules_it_out() {
    let slices = slices(&[(0.0, &[("C", 60, 1, true)]), (1.0, &[("D", 62, 1, true)]), (2.0, &[])]);
    assert_eq!(hear_through(&slices, chord("C", Quality::Major), 0, 1), Err(Ruled::NoKind));
}

#[test]
fn the_ninth_of_a_dominant_seventh_struck_again_and_left_by_leap_leaves_the_chord_in_play() {
    let a_seventh: [Spec; 3] = [("A", 45, 1, true), ("C#", 61, 2, true), ("G", 67, 3, true)];
    let slices = slices(&[
        (0.0, &[a_seventh.as_slice(), &[("B", 83, 4, true)]].concat()),
        (1.0, &[held(&a_seventh).as_slice(), &[("B", 83, 4, true)]].concat()),
        (2.0, &[held(&a_seventh).as_slice(), &[("E", 76, 4, true)]].concat()),
    ]);
    assert!(hear_through(&slices, chord("A", Quality::DominantSeventh), 0, 2).is_ok());
}
