//! Tests of `harmo::rules::chord::gathered`.

use super::condition::{Spec, chord, slices};
use harmo::rules::chord::gathered::{can_stand_at, is_gathered};
use harmo::score::slicing::Slice;
use harmo::theory::chord::Quality;

/// A line played alone in even notes, each a name, a pitch and the metric level it falls on.
fn line(notes: &[(&'static str, i32, u8)]) -> Vec<Slice> {
    let struck: Vec<[Spec; 1]> = notes.iter().map(|&(name, midi, _)| [(name, midi, 1, true)]).collect();
    let specs: Vec<(f64, &[Spec])> =
        struck.iter().enumerate().map(|(i, note)| (i as f64 * 0.5, &note[..])).collect();
    let mut slices = slices(&specs);
    slices.iter_mut().zip(notes).for_each(|(slice, &(.., level))| slice.notes[0].onset_level = level);
    slices
}

fn gathers(notes: &[(&'static str, i32, u8)], root: &str, quality: Quality) -> bool {
    is_gathered(&line(notes), (0, notes.len() - 1), chord(root, quality))
}

#[test]
fn a_broken_chord_is_gathered() {
    assert!(gathers(&[("C", 60, 2), ("G", 67, 0), ("E", 64, 1), ("G", 67, 0)], "C", Quality::Major));
}

/// As in Haydn's op. 20 no. 3, third movement, m. 108.
const RUN: &[(&str, i32, u8)] = &[
    ("E", 64, 0),
    ("F", 65, 1),
    ("F#", 66, 0),
    ("G", 67, 2),
    ("A", 69, 0),
    ("Bb", 70, 1),
    ("B", 71, 0),
    ("C", 72, 2),
];

#[test]
fn a_chromatic_run_gathers_no_chord_of_its_weak_notes() {
    assert!(!gathers(RUN, "F", Quality::Major));
}

#[test]
fn a_weaker_passing_tone_to_a_chord_tone_leaves_the_note_before_heard() {
    assert!(gathers(&[("C", 60, 2), ("D", 62, 1), ("E", 64, 2)], "C", Quality::Major));
}

#[test]
fn a_passing_tone_as_strong_as_the_note_before_leaves_it() {
    assert!(!gathers(&[("C", 60, 1), ("D", 62, 1), ("E", 64, 1)], "C", Quality::Major));
}

#[test]
fn a_weak_note_that_goes_on_to_no_chord_tone_leaves_the_note_before_it() {
    assert!(!gathers(&[("C", 60, 2), ("Bb", 58, 1), ("F", 53, 2), ("E", 52, 1)], "C", Quality::Major));
}

#[test]
fn a_step_to_a_stronger_note_ends_a_note_left_by_leap_before() {
    assert!(!gathers(&[("C", 60, 1), ("G", 67, 0), ("D", 62, 2), ("E", 64, 1)], "C", Quality::Major));
}

#[test]
fn a_root_that_steps_down_to_the_seventh_is_still_heard() {
    assert!(gathers(&[("G", 67, 1), ("F", 65, 2)], "G", Quality::DominantSeventh));
}

#[test]
fn a_diminished_seventh_chord_is_gathered_without_its_fifth() {
    assert!(gathers(&[("B", 59, 1), ("D", 62, 1), ("Ab", 68, 1)], "B", Quality::DiminishedSeventh));
}

#[test]
fn a_step_in_another_line_leaves_a_note_heard() {
    let specs: [(f64, &[Spec]); 2] =
        [(0.0, &[("C", 60, 1, true), ("D", 74, 2, true)]), (0.5, &[("E", 64, 1, true), ("D", 62, 2, true)])];
    let mut slices = slices(&specs);
    slices[1].notes.iter_mut().for_each(|note| note.onset_level = 2);
    assert!(is_gathered(&slices, (0, 1), chord("C", Quality::Major)));
}

/// Whether C major can stand between its G and its E where the notes given sound, a line having left the C by step.
fn c_major_stands_over(between: &[Spec]) -> bool {
    let specs: [(f64, &[Spec]); 4] = [
        (0.0, &[("C", 60, 1, true)]),
        (1.0, &[("D", 62, 1, true), ("G", 67, 2, true)]),
        (2.0, between),
        (3.0, &[("E", 64, 1, true)]),
    ];
    can_stand_at(2, &slices(&specs), (0, 3), chord("C", Quality::Major))
}

#[test]
fn a_chord_never_gathered_gives_way_to_another_stated_in_full() {
    assert!(!c_major_stands_over(&[("D", 62, 1, true), ("F", 65, 2, true), ("A", 69, 3, true)]));
}

#[test]
fn a_chord_never_gathered_stays_open_over_notes_that_state_no_chord() {
    assert!(c_major_stands_over(&[("D", 62, 1, true), ("G", 67, 2, true)]));
}

#[test]
fn a_chord_never_gathered_stays_open_over_a_line_alone() {
    assert!(c_major_stands_over(&[("D", 62, 1, true)]));
}
