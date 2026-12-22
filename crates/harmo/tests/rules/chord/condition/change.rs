use super::{Spec, chord, hear_through, slices};
use harmo::engine::chord::listening::ChordListening;
use harmo::rules::chord::condition::Ruled;
use harmo::rules::chord::condition::change::unsettled_from;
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
fn a_bass_moving_on_outside_the_chord_before_it_returns_rules_it_out() {
    let on_b = [("B", 47, 1, true), ("F", 65, 2, false), ("A", 69, 3, false), ("E", 76, 4, false)];
    assert_eq!(heard_going_on(&on_b, 3), Err(Ruled::ChangeNotReturned));
}

#[test]
fn a_bass_moving_within_the_chord_before_it_returns_keeps_the_change_in_play() {
    let on_e = [("E", 52, 1, true), ("F", 65, 2, false), ("A", 69, 3, false), ("E", 76, 4, false)];
    assert_eq!(heard_going_on(&on_e, 3).unwrap().change.map(|change| change.bass), Some(52));
}

/// C major over C3 struck again, its fifth and root above, while D minor's F is held over it.
const C_MAJOR_UNDER_F: [Spec; 5] =
    [("C", 48, 1, true), ("F", 65, 2, false), ("G", 67, 3, true), ("C", 72, 4, true), ("E", 76, 5, true)];

#[test]
fn the_chord_returns_complete_over_its_root_under_a_suspension() {
    assert_eq!(heard(&D_MINOR, &C_MAJOR_UNDER_F, 2).unwrap().change, None);
}

#[test]
fn the_chord_does_not_return_complete_over_its_third_under_a_suspension() {
    let mut over_e = C_MAJOR_UNDER_F;
    over_e[0] = ("E", 52, 1, true);
    assert!(heard(&D_MINOR, &over_e, 2).unwrap().change.is_some());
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

/// C major left for D minor, back complete under the suspended F, and left again for D minor before A minor opens:
/// what is unsettled is C major from the second D minor, since the state heard the first one settled.
#[test]
fn a_kept_chord_is_unsettled_from_where_the_state_heard_the_last_change_enter() {
    let slices = slices(&[
        (0.0, &C_MAJOR),
        (1.0, &D_MINOR),
        (2.0, &C_MAJOR_UNDER_F),
        (3.0, &D_MINOR),
        (4.0, &A_MINOR_OVER_E),
    ]);
    let c_major = chord("C", Quality::Major);
    let change = hear_through(&slices, c_major, 0, 3).unwrap().change;
    let opening = (4, chord("A", Quality::Minor));
    assert_eq!(unsettled_from(&slices, (c_major, 0, change), opening), Some(3));
}

/// C major over G left for D minor over A, a bass neighbor, with the change still in play as G major opens.
#[test]
fn a_six_four_is_settled_where_it_goes_on_to_the_dominant_over_its_bass() {
    let d_minor_over_a = [("A", 45, 1, true), ("D", 62, 2, true), ("F", 65, 3, true), ("A", 69, 4, true)];
    let dominant = [("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true), ("G", 67, 4, true)];
    let slices = slices(&[(0.0, &SIX_FOUR), (1.0, &d_minor_over_a), (2.0, &dominant)]);
    let c_major = chord("C", Quality::Major);
    let change = hear_through(&slices, c_major, 0, 1).unwrap().change;
    let unsettled = |next| unsettled_from(&slices, (c_major, 0, change), (2, next));
    assert_eq!(unsettled(chord("G", Quality::Major)), None);
    assert_eq!(unsettled(chord("G", Quality::DominantSeventh)), None);
    assert_eq!(unsettled(chord("G", Quality::Minor)), Some(1));
}
