use super::{Spec, chord, slices};
use harmo::rules::chord::condition::stray::stray_note;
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
    let onset = |now| stray_note(&slices, f_major, (1, 3), now).map(|(onset, _)| onset);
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
