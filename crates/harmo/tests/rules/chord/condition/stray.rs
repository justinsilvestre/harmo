use super::{Spec, chord, slices};
use harmo::rules::chord::condition::stray::{Why, stray_note, unresolved_notes};
use harmo::score::slicing::Slice;
use harmo::theory::chord::Quality;

const F_MAJOR: [Spec; 3] = [("F", 53, 1, true), ("A", 57, 2, true), ("C", 60, 3, true)];
const F_MAJOR_HELD: [Spec; 3] = [("F", 53, 1, false), ("A", 57, 2, false), ("C", 60, 3, false)];

/// G5 over C major, struck again over F major and once more there, then the notes given, a beat to each slice.
fn g_over_f_major(after: &[Spec]) -> Vec<Slice> {
    slices(&[
        (0.0, &[("C", 48, 1, true), ("E", 52, 2, true), ("G", 55, 3, true), ("G", 79, 4, true)]),
        (1.0, &[F_MAJOR.as_slice(), &[("G", 79, 4, true)]].concat()),
        (2.0, &[F_MAJOR_HELD.as_slice(), &[("G", 79, 4, true)]].concat()),
        (3.0, after),
    ])
}

#[test]
fn a_pedal_point_above_the_bass_left_while_the_chord_goes_on_keeps_the_chord_from_being_offered() {
    let slices = g_over_f_major(&[F_MAJOR_HELD.as_slice(), &[("C", 84, 4, true)]].concat());
    let f_major = chord("F", Quality::Major);
    let onset = |now| stray_note(&slices, f_major, (1, 3), now).map(|stray| stray.onset);
    assert_eq!((onset(1), onset(2), onset(3)), (Some(1), Some(2), None));
}

#[test]
fn a_pedal_point_above_the_bass_that_ends_with_the_chord_keeps_nothing_from_being_offered() {
    let slices = g_over_f_major(&[("C", 48, 1, true), ("E", 52, 2, true), ("C", 84, 4, true)]);
    assert!(stray_note(&slices, chord("F", Quality::Major), (1, 2), 1).is_none());
}

#[test]
fn a_note_struck_again_and_left_by_step_down_is_a_suspension_not_a_pedal_point() {
    let slices = g_over_f_major(&[F_MAJOR_HELD.as_slice(), &[("F", 77, 4, true)]].concat());
    assert!(stray_note(&slices, chord("F", Quality::Major), (1, 3), 1).is_none());
}

#[test]
fn a_note_not_yet_heard_to_leave_keeps_nothing_from_being_offered() {
    let slices = g_over_f_major(&[F_MAJOR_HELD.as_slice(), &[("C", 84, 4, true)]].concat());
    assert!(stray_note(&slices[..3], chord("F", Quality::Major), (1, 2), 1).is_none());
}

#[test]
fn a_note_of_a_chord_that_delays_the_chord_over_its_bass_keeps_nothing_from_being_offered() {
    let slices = slices(&[
        (0.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true), ("G", 79, 4, true)]),
        (1.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true), ("B", 71, 4, true)]),
        (
            2.0,
            &[
                ("C", 48, 1, true),
                ("G", 55, 5, true),
                ("B", 59, 2, true),
                ("D", 62, 3, true),
                ("B", 71, 4, true),
            ],
        ),
        (
            3.0,
            &[
                ("C", 48, 1, false),
                ("G", 55, 5, false),
                ("C", 60, 2, true),
                ("E", 64, 3, true),
                ("E", 76, 4, true),
            ],
        ),
    ]);
    assert!(stray_note(&slices, chord("C", Quality::Major), (2, 3), 2).is_none());
}

/// G major, then D3 struck in the bass at the metric level given, with the notes given over it, and the bass moving on to
/// the note given after the beats given.
fn d_in_the_bass(level: u8, over: &[Spec], beats: f64, next: Spec) -> Vec<Slice> {
    let mut slices = slices(&[
        (0.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true), ("G", 67, 4, true)]),
        (2.0, &[&[("D", 50, 1, true)], over].concat()),
        (2.0 + beats, &[next]),
        (6.0, &[("C", 48, 1, true), ("E", 64, 2, true), ("G", 67, 3, true)]),
    ]);
    slices[1].metric_level = level;
    slices
}

const F_SHARP_A: [Spec; 2] = [("F#", 66, 3, true), ("A", 69, 4, true)];

#[test]
fn a_note_struck_on_a_beat_with_no_note_of_the_chord_keeps_it_from_being_offered_while_it_sounds() {
    let slices = d_in_the_bass(2, &F_SHARP_A, 2.0, ("G", 43, 1, true));
    let c_major = chord("C", Quality::Major);
    let why = |now| stray_note(&slices, c_major, (1, 2), now).map(|stray| (stray.onset, stray.why));
    assert_eq!((why(1), why(2)), (Some((1, Why::ChordNotSuggested)), None));
}

#[test]
fn a_bass_struck_with_one_note_of_the_chord_keeps_it_from_being_offered_only_on_a_strong_beat() {
    let over = [("E", 64, 3, true), ("A", 69, 4, true)];
    let stray = |level| {
        let slices = d_in_the_bass(level, &over, 2.0, ("G", 43, 1, true));
        stray_note(&slices, chord("C", Quality::Major), (1, 2), 1).map(|stray| stray.note.midi)
    };
    assert_eq!((stray(4), stray(2)), (Some(50), None));
}

#[test]
fn a_bass_struck_with_two_notes_of_the_chord_keeps_nothing_from_being_offered() {
    let slices = d_in_the_bass(4, &[("E", 64, 3, true), ("G", 67, 4, true)], 2.0, ("G", 43, 1, true));
    assert!(stray_note(&slices, chord("C", Quality::Major), (1, 2), 1).is_none());
}

#[test]
fn an_accented_note_that_resolves_by_step_within_the_chord_keeps_nothing_from_being_offered() {
    // The accented neighbor completes the harmony when it resolves (Burstein and Straus 2016, p. 285).
    let slices = d_in_the_bass(4, &[("E", 64, 3, true), ("A", 69, 4, true)], 2.0, ("C", 48, 1, true));
    assert!(stray_note(&slices, chord("C", Quality::Major), (1, 2), 1).is_none());
    assert!(stray_note(&slices, chord("C", Quality::Major), (1, 1), 1).is_some());
}

#[test]
fn a_note_shorter_than_a_beat_keeps_nothing_from_being_offered() {
    let slices = d_in_the_bass(4, &[("E", 64, 3, true), ("A", 69, 4, true)], 0.5, ("G", 43, 1, true));
    assert!(stray_note(&slices, chord("C", Quality::Major), (1, 2), 1).is_none());
}

/// C major held under a B that goes on to the note given, a beat to each slice.
fn b_over_c_major(next: Spec) -> Vec<Slice> {
    let held = [("C", 48, 1, false), ("E", 52, 2, false), ("G", 55, 3, false)];
    slices(&[
        (0.0, &[("C", 48, 1, true), ("E", 52, 2, true), ("G", 55, 3, true), ("B", 71, 4, true)]),
        (1.0, &[held.as_slice(), &[next]].concat()),
    ])
}

#[test]
fn a_note_that_goes_on_by_step_to_a_member_of_the_chord_is_resolved() {
    let slices = b_over_c_major(("C", 72, 4, true));
    assert!(unresolved_notes(&slices, chord("C", Quality::Major), 1, 0).is_empty());
}

#[test]
fn a_note_that_leaps_to_a_member_of_the_chord_is_unresolved() {
    let slices = b_over_c_major(("E", 76, 4, true));
    let midi: Vec<i32> =
        unresolved_notes(&slices, chord("C", Quality::Major), 1, 0).iter().map(|note| note.midi).collect();
    assert_eq!(midi, [71]);
}

#[test]
fn a_note_that_goes_on_by_step_only_once_the_chord_has_ended_is_unresolved() {
    let slices = b_over_c_major(("C", 72, 4, true));
    assert_eq!(unresolved_notes(&slices, chord("C", Quality::Major), 0, 0).len(), 1);
}
