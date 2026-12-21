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

/// The A struck on the half beat comes on a weaker beat than the E its line leaps to, as an anticipation must.
#[test]
fn a_free_anticipation_whose_line_moves_on_while_the_chord_goes_on_rules_it_out() {
    let mut slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("C", 72, 4, true)]].concat()),
        (0.5, &[held(&C_MAJOR).as_slice(), &[("A", 81, 4, true)]].concat()),
        (1.0, &[held(&C_MAJOR).as_slice(), &[("E", 76, 4, true)]].concat()),
    ]);
    slices[0].metric_level = 2;
    slices[2].metric_level = 2;
    assert_eq!(hear_through(&slices, chord("C", Quality::Major), 0, 2), Err(Ruled::UnansweredAnticipation));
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

/// The B is struck again at its pitch while the chord goes on, so it is the B held on, judged by its leap away.
#[test]
fn a_note_struck_again_that_began_outside_any_triad_and_leaps_away_rules_the_chord_out() {
    let slices = slices(&[
        (0.0, &[("E", 40, 1, true), ("B", 59, 3, true)]),
        (1.0, &[("E", 40, 1, true), ("C#", 61, 2, true), ("A#", 70, 4, true), ("B", 59, 3, true)]),
        (1.5, &[("E", 40, 1, false), ("C#", 61, 2, false), ("A#", 70, 4, false), ("B", 59, 3, true)]),
        (2.0, &[("E", 40, 1, false), ("C#", 61, 2, false), ("A#", 70, 4, false), ("E", 52, 3, true)]),
    ]);
    assert_eq!(hear_through(&slices, chord("A#", Quality::Diminished), 1, 3), Err(Ruled::NoKind));
}

/// Over C major, a D reached by step from C on the beat and struck again on the half beat while the chord goes on
/// anticipates nothing: it is the D held on, left by step back to C, a neighbor tone.
#[test]
fn a_tone_struck_again_while_the_chord_goes_on_is_judged_by_its_first_move_to_another_pitch() {
    let mut slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("C", 72, 4, true)]].concat()),
        (1.0, &[C_MAJOR.as_slice(), &[("D", 74, 4, true)]].concat()),
        (1.5, &[held(&C_MAJOR).as_slice(), &[("D", 74, 4, true)]].concat()),
        (2.0, &[C_MAJOR.as_slice(), &[("C", 72, 4, true)]].concat()),
    ]);
    slices[0].metric_level = 2;
    slices[1].metric_level = 2;
    slices[3].metric_level = 2;
    assert!(hear_through(&slices, chord("C", Quality::Major), 0, 3).is_ok());
}

/// As above, but the D is reached on the half beat and struck again on the beat: struck again on a stronger beat
/// than its first striking while the chord goes on, it is no tone held on, and it anticipates nothing, so the chord
/// is ruled out.
#[test]
fn a_tone_struck_again_on_a_stronger_beat_while_the_chord_goes_on_rules_the_chord_out() {
    let mut slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("C", 72, 4, true)]].concat()),
        (0.5, &[held(&C_MAJOR).as_slice(), &[("D", 74, 4, true)]].concat()),
        (1.0, &[C_MAJOR.as_slice(), &[("D", 74, 4, true)]].concat()),
        (1.5, &[held(&C_MAJOR).as_slice(), &[("C", 72, 4, true)]].concat()),
    ]);
    slices[0].metric_level = 2;
    slices[2].metric_level = 2;
    assert!(hear_through(&slices, chord("C", Quality::Major), 0, 3).is_err());
}

/// Over C major, a D reached by step on the beat and struck again on each half beat after it, with no move to
/// another pitch heard within the look-ahead: no tone held on, so the chord is ruled out.
#[test]
fn a_tone_struck_again_with_no_move_heard_rules_the_chord_out() {
    let mut slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("C", 72, 4, true)]].concat()),
        (1.0, &[C_MAJOR.as_slice(), &[("D", 74, 4, true)]].concat()),
        (1.5, &[held(&C_MAJOR).as_slice(), &[("D", 74, 4, true)]].concat()),
        (2.0, &[held(&C_MAJOR).as_slice(), &[("D", 74, 4, true)]].concat()),
        (2.5, &[held(&C_MAJOR).as_slice(), &[("D", 74, 4, true)]].concat()),
        (3.0, &[held(&C_MAJOR).as_slice(), &[("D", 74, 4, true)]].concat()),
        (3.5, &[held(&C_MAJOR).as_slice(), &[("D", 74, 4, true)]].concat()),
    ]);
    slices[0].metric_level = 2;
    slices[1].metric_level = 2;
    assert!(hear_through(&slices, chord("C", Quality::Major), 0, 5).is_err());
}

/// As above, but the D, struck again, leaps away to G: no kind leaves a tone so, and the chord is ruled out.
#[test]
fn a_tone_struck_again_and_left_by_leap_rules_the_chord_out() {
    let mut slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("C", 72, 4, true)]].concat()),
        (1.0, &[C_MAJOR.as_slice(), &[("D", 74, 4, true)]].concat()),
        (1.5, &[held(&C_MAJOR).as_slice(), &[("D", 74, 4, true)]].concat()),
        (2.0, &[C_MAJOR.as_slice(), &[("A", 69, 4, true)]].concat()),
    ]);
    slices[0].metric_level = 2;
    slices[1].metric_level = 2;
    slices[3].metric_level = 2;
    assert!(hear_through(&slices, chord("C", Quality::Major), 0, 3).is_err());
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
