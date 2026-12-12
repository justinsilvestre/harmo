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
