use super::{Spec, chord, hear_through, slices};
use harmo::engine::chord::listening::ChordListening;
use harmo::rules::chord::condition::Ruled;
use harmo::theory::chord::Quality;

const C_MAJOR: [Spec; 4] = [("C", 48, 1, true), ("E", 64, 2, true), ("G", 67, 3, true), ("C", 72, 4, true)];

/// D minor over a bass that steps up from C, its upper notes stepping up from C major.
const D_MINOR: [Spec; 4] = [("D", 50, 1, true), ("F", 65, 2, true), ("A", 69, 3, true), ("D", 74, 4, true)];

/// A minor over E, the bass stepping up from D minor.
const A_MINOR_OVER_E: [Spec; 4] =
    [("E", 52, 1, true), ("E", 64, 2, true), ("A", 69, 3, true), ("C", 72, 4, true)];

/// Hears C major, then the second slice, then the third, up to and including slice `last`.
fn heard(second: &[Spec], third: &[Spec], last: usize) -> Result<ChordListening, Ruled> {
    let slices = slices(&[(0.0, &C_MAJOR), (1.0, second), (2.0, third)]);
    hear_through(&slices, chord("C", Quality::Major), 0, last)
}

#[test]
fn another_chord_over_a_bass_that_leaps_rules_the_chord_out() {
    let a_minor = [("A", 45, 1, true), ("E", 64, 2, false), ("A", 69, 3, true), ("C", 72, 4, false)];
    let after = [("G", 43, 1, true), ("E", 64, 2, false), ("G", 67, 3, true), ("C", 72, 4, false)];
    assert_eq!(heard(&a_minor, &after, 1), Err(Ruled::ChangeByLeap));
}

#[test]
fn another_chord_over_a_bass_that_steps_puts_a_change_in_play() {
    assert!(heard(&D_MINOR, &A_MINOR_OVER_E, 1).unwrap().change.is_some());
}

#[test]
fn the_return_of_the_chord_settles_the_change() {
    let c_over_e = [("E", 52, 1, true), ("G", 67, 2, true), ("C", 72, 3, true), ("E", 76, 4, true)];
    assert_eq!(heard(&D_MINOR, &c_over_e, 2).unwrap().change, None);
}

#[test]
fn a_bass_moving_on_under_another_chord_rules_the_chord_out() {
    assert_eq!(heard(&D_MINOR, &A_MINOR_OVER_E, 2), Err(Ruled::ChangeNotReturned));
}

/// D minor's upper notes held over its bass while the top voice steps on from D to E: the notes no longer hold
/// a whole triad, but D minor's F and A still sound and C major's members have not come back.
const D_MINOR_GOING_ON: [Spec; 4] =
    [("D", 50, 1, false), ("F", 65, 2, false), ("A", 69, 3, false), ("E", 76, 4, true)];

/// Hears C major, D minor over a bass that steps up from C, D minor going on under a top voice that steps on,
/// then `fourth`, up to and including slice `last`.
fn heard_going_on(fourth: &[Spec], last: usize) -> Result<ChordListening, Ruled> {
    let slices = slices(&[(0.0, &C_MAJOR), (1.0, &D_MINOR), (2.0, &D_MINOR_GOING_ON), (3.0, fourth)]);
    hear_through(&slices, chord("C", Quality::Major), 0, last)
}

#[test]
fn the_other_chord_goes_on_until_the_chord_returns() {
    assert!(heard_going_on(&C_MAJOR, 2).unwrap().change.is_some());
}

#[test]
fn the_return_of_the_chord_after_the_other_chord_goes_on_settles_the_change() {
    let c_over_e = [("E", 52, 1, true), ("G", 67, 2, true), ("C", 72, 3, true), ("E", 76, 4, false)];
    assert_eq!(heard_going_on(&c_over_e, 3).unwrap().change, None);
}

#[test]
fn a_bass_moving_on_before_the_chord_returns_rules_it_out() {
    let on_e = [("E", 52, 1, true), ("F", 65, 2, false), ("A", 69, 3, false), ("E", 76, 4, false)];
    assert_eq!(heard_going_on(&on_e, 3), Err(Ruled::ChangeNotReturned));
}

/// C major over G: a cadential six-four, whose sixth and fourth delay the dominant over its bass.
const SIX_FOUR: [Spec; 4] = [("G", 43, 1, true), ("C", 60, 2, true), ("E", 64, 3, true), ("G", 67, 4, true)];

/// Hears G major from the six-four to the slice that follows it.
fn heard_from_six_four(after: &[Spec]) -> Result<ChordListening, Ruled> {
    let slices = slices(&[(0.0, &SIX_FOUR), (1.0, after)]);
    hear_through(&slices, chord("G", Quality::Major), 0, 1)
}

#[test]
fn another_chord_stated_at_the_first_slice_puts_a_change_in_play() {
    let slices = slices(&[(0.0, &SIX_FOUR)]);
    assert!(hear_through(&slices, chord("G", Quality::Major), 0, 0).unwrap().change.is_some());
}

#[test]
fn embellishments_resolving_over_the_bass_settle_the_chord() {
    let dominant = [("G", 43, 1, false), ("B", 59, 2, true), ("D", 62, 3, true), ("G", 67, 4, false)];
    assert_eq!(heard_from_six_four(&dominant).unwrap().change, None);
}

#[test]
fn a_bass_moving_before_the_embellishments_resolve_rules_the_chord_out() {
    let passing = [("A", 45, 1, true), ("C", 60, 2, false), ("E", 64, 3, false), ("G", 67, 4, false)];
    assert_eq!(heard_from_six_four(&passing), Err(Ruled::ChangeNotReturned));
}

/// Hears F major seventh as a figure's F leaps up to its C within a beat, or on the next beat, A held above or struck again.
fn heard_in_a_figure(level: u8, is_held: bool) -> Result<ChordListening, Ruled> {
    let root = [("F", 41, 1, true), ("A", 69, 2, true), ("E", 76, 3, true)];
    let fifth = [("C", 48, 1, true), ("A", 69, 2, !is_held), ("E", 76, 3, true)];
    let mut slices = slices(&[(0.0, &root), (0.25, &fifth)]);
    (slices[0].metric_level, slices[1].metric_level) = (4, level);
    hear_through(&slices, chord("F", Quality::MajorSeventh), 0, 1)
}

#[test]
fn a_figure_leaping_from_the_root_under_a_held_note_states_no_triad_without_it() {
    assert_eq!(heard_in_a_figure(0, true).unwrap().change, None);
}

#[test]
fn a_triad_without_the_root_is_another_chord_on_a_beat_or_where_no_note_is_held() {
    assert_eq!(heard_in_a_figure(2, true), Err(Ruled::ChangeByLeap));
    assert_eq!(heard_in_a_figure(0, false), Err(Ruled::ChangeByLeap));
}
