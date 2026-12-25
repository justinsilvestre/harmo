//! Tests of `harmo::rules::chord::gathered`: a line of eighth notes, by itself unless a note is held under it.

use super::condition::{chord, slices};
use harmo::rules::chord::gathered::is_gathered;
use harmo::theory::chord::Quality;

/// Reports whether a line played alone in even notes gathers a chord.
fn gathers(line: &[(&'static str, i32)], root: &str, quality: Quality) -> bool {
    let notes: Vec<_> = line.iter().map(|&(name, midi)| [(name, midi, 1, true)]).collect();
    let specs: Vec<(f64, &[_])> = notes.iter().enumerate().map(|(i, n)| (i as f64 * 0.5, &n[..])).collect();
    is_gathered(&slices(&specs), (0, line.len() - 1), chord(root, quality))
}

#[test]
fn a_broken_chord_is_gathered() {
    assert!(gathers(&[("C", 60), ("G", 67), ("E", 64), ("G", 67)], "C", Quality::Major));
}

/// As in Haydn's op. 20 no. 3, third movement, m. 108.
#[test]
fn a_chromatic_run_gathers_no_chord() {
    let run = [("F", 65), ("F#", 66), ("G", 67), ("A", 69), ("Bb", 70), ("B", 71), ("C", 72)];
    assert!(!gathers(&run, "F", Quality::Major));
}

#[test]
fn a_step_to_another_note_ends_a_note_that_was_left_by_leap() {
    assert!(!gathers(&[("C", 60), ("G", 67), ("D", 62), ("E", 64)], "C", Quality::Major));
}

#[test]
fn a_root_that_steps_down_to_the_seventh_is_still_heard() {
    assert!(gathers(&[("B", 59), ("G", 67), ("F", 65)], "G", Quality::DominantSeventh));
}

#[test]
fn a_step_in_another_line_leaves_a_note_heard() {
    let specs: [(f64, &[_]); 2] =
        [(0.0, &[("C", 60, 1, true), ("D", 74, 2, true)]), (0.5, &[("E", 64, 1, true), ("D", 62, 2, true)])];
    assert!(is_gathered(&slices(&specs), (0, 1), chord("C", Quality::Major)));
}
