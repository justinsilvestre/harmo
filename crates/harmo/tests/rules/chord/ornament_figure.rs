use harmo::rules::chord::ornament_figure::*;
use harmo::score::slicing::{Slice, SliceNote};

fn note(midi: i32, attacked: bool, onset_level: u8) -> SliceNote {
    SliceNote { voice: 1, tpc: 0, midi, attacked, part: 0, melody: false, onset_level }
}

fn slice(start: f64, notes: Vec<SliceNote>, metric_level: u8) -> Slice {
    Slice {
        start,
        duration: 0.5,
        notes,
        measure: 0,
        metric_level,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    }
}

/// C, D, E in eighth notes over a held bass, with D off the beat.
fn passing_line() -> Vec<Slice> {
    vec![
        slice(0.0, vec![note(48, true, 4), note(60, true, 4)], 4),
        slice(0.5, vec![note(48, false, 4), note(62, true, 1)], 1),
        slice(1.0, vec![note(48, false, 4), note(64, true, 2)], 2),
    ]
}

#[test]
fn a_weak_note_between_steps_is_passing() {
    let slices = passing_line();
    assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[1]), Some(OrnamentFigure::Passing));
}

#[test]
fn a_held_note_that_moves_on_is_not_passing() {
    let slices = passing_line();
    assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[0]), None);
}

#[test]
fn a_note_held_into_a_beat_and_resolved_down_by_step_is_a_suspension() {
    let slices = vec![
        slice(0.0, vec![note(48, true, 2), note(65, true, 1)], 1),
        slice(0.5, vec![note(43, true, 2), note(65, false, 1)], 2),
        slice(1.0, vec![note(43, false, 2), note(64, true, 1)], 1),
    ];
    assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[1]), Some(OrnamentFigure::Suspension));
}

#[test]
fn a_note_held_into_a_beat_and_rising_is_no_suspension() {
    let slices = vec![
        slice(0.0, vec![note(65, true, 1)], 1),
        slice(0.5, vec![note(65, false, 1)], 2),
        slice(1.0, vec![note(67, true, 1)], 1),
    ];
    assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[0]), None);
}

/// F struck off the beat and again on the beat over a new bass, then E over the bass held,
/// unless `bass_moves`, when the bass is struck again with E.
fn restruck_f(bass_moves: bool) -> Vec<Slice> {
    vec![
        slice(0.0, vec![note(48, true, 1), note(65, true, 1)], 1),
        slice(0.5, vec![note(43, true, 2), note(65, true, 2)], 2),
        slice(1.0, vec![note(43, bass_moves, 2), note(64, true, 1)], 1),
    ]
}

#[test]
fn a_note_struck_again_on_a_beat_and_resolved_down_over_the_bass_is_a_suspension() {
    let slices = restruck_f(false);
    assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[1]), Some(OrnamentFigure::RestruckSuspension));
}

#[test]
fn a_note_struck_again_that_resolves_as_the_bass_moves_is_no_suspension() {
    let slices = restruck_f(true);
    assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[1]), None);
}
