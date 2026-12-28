//! Tests of `harmo::rules::chord::let_go`.

use super::condition::{Spec, chord, slices};
use harmo::pitch::tpc_from_name;
use harmo::rules::chord::let_go::{goes_on_as, let_go};
use harmo::score::slicing::Slice;
use harmo::theory::chord::Quality;
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;

type Seventh = (&'static str, Quality);

const D_MINOR_SEVENTH: Seventh = ("D", Quality::MinorSeventh);

/// A chord named in C major.
fn in_c((root, quality): Seventh, bass: &str) -> Label {
    let tpc = |name| tpc_from_name(name).unwrap();
    Label::new(Key::new(tpc("C"), Mode::Major), None, chord(root, quality), tpc(bass))
}

/// D, F and A held while another line plays the notes given, one to a beat, each a name, a pitch and the metric level it falls
/// on. A note without a name is a rest.
fn over_d_minor(line: &[(&'static str, i32, u8)]) -> Vec<Slice> {
    let held = |struck: bool| [("D", 50, 1, struck), ("F", 53, 2, struck), ("A", 57, 3, struck)];
    let notes = |(at, &(name, midi, _)): (usize, &(&'static str, i32, u8))| -> Vec<Spec> {
        let own = (!name.is_empty()).then_some((name, midi, 4, true));
        held(at == 0).into_iter().chain(own).collect()
    };
    let specs: Vec<Vec<Spec>> = line.iter().enumerate().map(notes).collect();
    let timed: Vec<(f64, &[Spec])> = specs.iter().enumerate().map(|(i, s)| (i as f64, &s[..])).collect();
    let mut slices = slices(&timed);
    for (slice, &(.., level)) in slices.iter_mut().zip(line) {
        slice.notes.iter_mut().filter(|note| note.voice == 4).for_each(|note| note.onset_level = level);
    }
    slices
}

/// The triad that ii7 in C major goes on as at slice `now`, while the line given sounds over D, F and A.
fn left_of_ii7(line: &[(&'static str, i32, u8)], now: usize) -> Option<Label> {
    let slices = over_d_minor(line);
    let label = in_c(D_MINOR_SEVENTH, "D");
    let let_go = let_go(&slices, (0, line.len() - 1), now, &label)?;
    goes_on_as(&label, &let_go, &slices[now])
}

#[test]
fn a_seventh_left_by_step_leaves_the_triad() {
    assert_eq!(left_of_ii7(&[("C", 60, 1), ("B", 59, 1)], 1), Some(in_c(("D", Quality::Minor), "D")));
}

#[test]
fn a_seventh_still_sounding_is_kept() {
    assert_eq!(left_of_ii7(&[("C", 60, 1), ("B", 59, 1)], 0), None);
}

#[test]
fn a_seventh_left_by_leap_or_into_a_rest_is_kept() {
    assert_eq!(left_of_ii7(&[("C", 60, 1), ("A", 57, 1)], 1), None);
    assert_eq!(left_of_ii7(&[("C", 60, 1), ("", 0, 1), ("B", 59, 1)], 2), None);
}

#[test]
fn a_seventh_that_comes_back_before_the_chord_ends_never_left() {
    let line = [("C", 60, 1), ("B", 59, 1), ("C", 60, 1), ("B", 59, 1)];
    assert_eq!(left_of_ii7(&line, 1), None);
    assert!(left_of_ii7(&line, 3).is_some());
    // While only the first two notes have been heard, nothing says that it will.
    assert!(left_of_ii7(&line[..2], 1).is_some());
}

/// As in Bach's chorale 283, m. 10, beat 2, where E moves through a short F♯ to G over B and D.
#[test]
fn a_weaker_passing_note_to_a_chord_tone_leaves_the_member_heard() {
    assert_eq!(left_of_ii7(&[("C", 60, 2), ("B", 59, 1), ("A", 57, 2)], 1), None);
    assert!(left_of_ii7(&[("C", 60, 1), ("B", 59, 1), ("A", 57, 1)], 1).is_some());
}

#[test]
fn a_chord_that_pulls_toward_a_goal_keeps_its_seventh() {
    let slices = slices(&[
        (0.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("F", 65, 3, true)]),
        (1.0, &[("G", 43, 1, false), ("B", 59, 2, false), ("E", 64, 3, true)]),
    ]);
    assert!(let_go(&slices, (0, 1), 1, &in_c(("G", Quality::DominantSeventh), "G")).is_none());
    let leading = in_c(("B", Quality::HalfDiminishedSeventh), "B");
    let supertonic =
        Label::new(Key::new(tpc_from_name("A").unwrap(), Mode::Minor), None, leading.chord(), leading.root);
    let slices = over_b_diminished();
    assert!(let_go(&slices, (0, 1), 1, &leading).is_none());
    assert!(let_go(&slices, (0, 1), 1, &supertonic).is_some());
}

/// B, D and F held while A above them moves down to G.
fn over_b_diminished() -> Vec<Slice> {
    slices(&[
        (0.0, &[("B", 47, 1, true), ("D", 50, 2, true), ("F", 53, 3, true), ("A", 57, 4, true)]),
        (1.0, &[("B", 47, 1, false), ("D", 50, 2, false), ("F", 53, 3, false), ("G", 55, 4, true)]),
    ])
}

/// C, E and G over A, which moves down to G: C major is what remains, over the G.
#[test]
fn a_root_left_by_step_leaves_the_triad_above_it() {
    let slices = slices(&[
        (0.0, &[("A", 45, 1, true), ("C", 60, 2, true), ("E", 64, 3, true), ("G", 67, 4, true)]),
        (1.0, &[("G", 43, 1, true), ("C", 60, 2, false), ("E", 64, 3, false), ("G", 67, 4, false)]),
    ]);
    let label = in_c(("A", Quality::MinorSeventh), "A");
    let let_go = let_go(&slices, (0, 1), 1, &label).unwrap();
    assert!(let_go.root.is_some() && let_go.seventh.is_none());
    let step = let_go.root.unwrap();
    assert_eq!([step.from, step.to].map(|note| (note.slice(), note.note(&slices).midi)), [(0, 45), (1, 43)]);
    assert_eq!(goes_on_as(&label, &let_go, &slices[1]), Some(in_c(("C", Quality::Major), "G")));
}
