use super::*;
use crate::pitch::tpc_from_name;

fn note(name: &str, midi: i32, attacked: bool) -> SliceNote {
    let tpc = tpc_from_name(name).unwrap();
    SliceNote { tpc, midi, attacked, onset_level: 0, part: 0, voice: 1, melody: true }
}

/// Returns a line of eighth notes, one slice each, where `None` is a rest and a name ending in `~` is held
/// on from the slice before.
fn line(names: &[Option<(&str, i32)>]) -> Vec<Slice> {
    let slice = |(index, entry): (usize, &Option<(&str, i32)>)| Slice {
        start: index as f64 * 0.5,
        duration: 0.5,
        notes: entry
            .iter()
            .map(|&(name, midi)| note(name.trim_end_matches('~'), midi, !name.ends_with('~')))
            .collect(),
        measure: 0,
        metric_level: 0,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    names.iter().enumerate().map(slice).collect()
}

/// Returns the kind of the note at slice `index` of the line, struck there and not held into the chord.
fn struck_kind(names: &[Option<(&str, i32)>], index: usize) -> Option<NonchordKind> {
    let slices = line(names);
    NoteLine::of(&slices, index, &slices[index].notes[0]).kind(false, false)
}

/// Returns the kind of the note at slice `index`, held into the chord there.
fn held_kind(names: &[Option<(&str, i32)>], index: usize, began_as_chord_tone: bool) -> Option<NonchordKind> {
    let slices = line(names);
    NoteLine::of(&slices, index, &slices[index].notes[0]).kind(true, began_as_chord_tone)
}

const C4: Option<(&str, i32)> = Some(("C", 60));
const D4: Option<(&str, i32)> = Some(("D", 62));
const E4: Option<(&str, i32)> = Some(("E", 64));
const F4: Option<(&str, i32)> = Some(("F", 65));
const G4: Option<(&str, i32)> = Some(("G", 67));
const A4: Option<(&str, i32)> = Some(("A", 69));
const B3: Option<(&str, i32)> = Some(("B", 59));
const A3: Option<(&str, i32)> = Some(("A", 57));

#[test]
fn a_note_between_steps_in_one_direction_is_a_passing_tone() {
    assert_eq!(struck_kind(&[C4, D4, E4], 1), Some(NonchordKind::PassingTone));
}

#[test]
fn a_note_between_steps_that_turn_back_is_a_neighboring_tone() {
    assert_eq!(struck_kind(&[C4, D4, C4], 1), Some(NonchordKind::NeighboringTone));
}

#[test]
fn a_note_held_into_the_chord_and_left_by_step_down_is_a_suspension() {
    assert_eq!(held_kind(&[F4, Some(("F~", 65)), E4], 1, false), Some(NonchordKind::Suspension));
}

#[test]
fn a_note_struck_again_and_left_by_step_down_is_a_suspension() {
    assert_eq!(struck_kind(&[F4, F4, E4], 1), Some(NonchordKind::Suspension));
}

#[test]
fn a_note_held_into_the_chord_and_left_by_step_up_is_a_retardation() {
    let b4 = Some(("B", 71));
    assert_eq!(
        held_kind(&[b4, Some(("B~", 71)), Some(("C", 72))], 1, false),
        Some(NonchordKind::Retardation)
    );
}

#[test]
fn a_suspension_that_reaches_its_resolution_after_other_tones_is_embellished() {
    let names = [G4, Some(("G~", 67)), D4, F4];
    assert_eq!(held_kind(&names, 1, false), Some(NonchordKind::EmbellishedSuspension));
}

#[test]
fn a_note_reached_by_leap_and_left_by_step_is_an_appoggiatura() {
    assert_eq!(struck_kind(&[C4, A4, G4], 1), Some(NonchordKind::Appoggiatura));
}

#[test]
fn a_note_reached_by_leap_from_above_and_left_by_step_up_is_an_appoggiatura() {
    assert_eq!(struck_kind(&[A4, E4, F4], 1), Some(NonchordKind::Appoggiatura));
}

#[test]
fn a_note_reached_by_step_and_left_by_leap_the_other_way_is_an_escape_tone() {
    assert_eq!(struck_kind(&[C4, D4, B3, A3], 1), Some(NonchordKind::EscapeTone));
}

#[test]
fn a_note_reached_by_step_and_left_by_leap_the_same_way_is_an_incomplete_neighbor() {
    assert_eq!(struck_kind(&[C4, D4, G4], 1), Some(NonchordKind::IncompleteNeighbor));
}

#[test]
fn an_escape_tone_whose_appoggiatura_returns_to_the_tone_opens_a_neighbor_group() {
    assert_eq!(struck_kind(&[C4, D4, B3, C4], 1), Some(NonchordKind::NeighborGroup));
}

#[test]
fn an_appoggiatura_after_an_escape_tone_from_the_tone_it_returns_to_closes_a_neighbor_group() {
    assert_eq!(struck_kind(&[C4, D4, B3, C4], 2), Some(NonchordKind::NeighborGroup));
}

#[test]
fn a_note_reached_by_step_and_left_by_the_same_tone_is_an_anticipation() {
    assert_eq!(struck_kind(&[D4, C4, C4], 1), Some(NonchordKind::Anticipation));
}

#[test]
fn a_note_reached_by_leap_and_left_by_the_same_tone_is_an_anticipation() {
    assert_eq!(struck_kind(&[G4, C4, C4], 1), Some(NonchordKind::Anticipation));
}

#[test]
fn a_held_note_that_began_as_a_chord_tone_is_a_pedal_point() {
    let names =
        [C4, Some(("C~", 60)), Some(("C~", 60)), Some(("C~", 60)), Some(("C~", 60)), Some(("C~", 60))];
    assert_eq!(held_kind(&names, 1, true), Some(NonchordKind::PedalPoint));
}

#[test]
fn a_held_note_that_did_not_begin_as_a_chord_tone_and_leaps_is_no_kind() {
    assert_eq!(held_kind(&[F4, Some(("F~", 65)), C4], 1, false), None);
}

#[test]
fn a_note_reached_and_left_by_leap_is_no_kind() {
    assert_eq!(struck_kind(&[C4, F4, A3], 1), None);
}

#[test]
fn a_note_after_a_rest_is_no_kind() {
    assert_eq!(struck_kind(&[C4, None, D4, E4], 2), None);
}

#[test]
fn a_note_left_after_the_look_ahead_is_no_kind() {
    let names = [C4, D4, Some(("D~", 62)), Some(("D~", 62)), Some(("D~", 62)), Some(("D~", 62)), E4];
    assert_eq!(struck_kind(&names, 1), None);
}

#[test]
fn a_note_held_on_within_the_chord_is_judged_by_its_own_approach() {
    let slices = line(&[C4, D4, Some(("D~", 62)), E4]);
    assert_eq!(
        NoteLine::of(&slices, 2, &slices[2].notes[0]).kind(false, false),
        Some(NonchordKind::PassingTone)
    );
}

#[test]
fn an_augmented_second_is_a_step() {
    let slices = line(&[Some(("Ab", 68)), Some(("B", 71))]);
    assert_eq!(NoteLine::of(&slices, 1, &slices[1].notes[0]).approach(), Motion::Step(1));
}

#[test]
fn a_minor_third_is_a_leap() {
    let slices = line(&[Some(("Ab", 68)), Some(("Cb", 71))]);
    assert_eq!(NoteLine::of(&slices, 1, &slices[1].notes[0]).approach(), Motion::Leap(1));
}

#[test]
fn a_pedal_struck_again_dates_from_its_first_strike() {
    let slices = line(&[E4, C4, C4, Some(("C~", 60))]);
    assert_eq!(pedal_onset(&slices, 3, &slices[3].notes[0]), 1);
}

const C3: Option<(&str, i32)> = Some(("C", 48));

#[test]
fn a_pedal_struck_again_an_octave_away_dates_from_its_first_strike() {
    let slices = line(&[E4, C4, C3, C4, C3]);
    assert_eq!(pedal_onset(&slices, 4, &slices[4].notes[0]), 1);
}

#[test]
fn a_pedal_across_a_short_rest_dates_from_before_the_rest() {
    let slices = line(&[E4, C4, None, C4]);
    assert_eq!(pedal_onset(&slices, 3, &slices[3].notes[0]), 1);
}

#[test]
fn a_pedal_across_a_long_rest_dates_from_before_the_rest() {
    let slices = line(&[E4, C4, None, None, None, C4]);
    assert_eq!(pedal_onset(&slices, 5, &slices[5].notes[0]), 1);
}

#[test]
fn a_note_struck_an_octave_from_a_pedal_that_began_as_a_chord_tone_is_a_pedal_point() {
    assert_eq!(struck_kind_over_pedal(&[A3, C4, C3, C4, A3, A3, A3, A3], 2), Some(NonchordKind::PedalPoint));
}

#[test]
fn a_note_struck_after_a_short_rest_from_a_pedal_that_began_as_a_chord_tone_is_a_pedal_point() {
    assert_eq!(
        struck_kind_over_pedal(&[A3, C4, None, C4, A3, A3, A3, A3], 3),
        Some(NonchordKind::PedalPoint)
    );
}

#[test]
fn a_note_after_a_rest_where_the_line_sounded_another_pitch_class_is_no_pedal_point() {
    assert_eq!(struck_kind_over_pedal(&[C4, D4, None, C4, A3, A3, A3, A3], 3), None);
}

#[test]
fn an_octave_is_a_leap_for_any_kind_but_the_pedal_point() {
    let slices = line(&[C3, C4]);
    assert_eq!(NoteLine::of(&slices, 1, &slices[1].notes[0]).approach(), Motion::Leap(1));
}

/// Returns the kind of the note at slice `index`, struck there, whose pitch began as a chord tone.
fn struck_kind_over_pedal(names: &[Option<(&str, i32)>], index: usize) -> Option<NonchordKind> {
    let slices = line(names);
    NoteLine::of(&slices, index, &slices[index].notes[0]).kind(false, true)
}

/// Returns whether the note at slice `index` of the line and the note it leaps to neighbour the note after them.
fn neighbours_next_pitch(names: &[Option<(&str, i32)>], index: usize) -> bool {
    let slices = line(names);
    let pitch = slices[index + 2].notes[0];
    NoteLine::of(&slices, index, &slices[index].notes[0]).neighbours(&pitch)
}

#[test]
fn a_note_after_a_rest_leaping_to_the_other_neighbour_of_the_next_note_neighbours_it() {
    assert!(neighbours_next_pitch(&[None, D4, B3, C4], 1));
}

#[test]
fn a_note_after_a_rest_whose_line_comes_to_a_third_away_does_not_neighbour_it() {
    assert!(!neighbours_next_pitch(&[None, D4, A3, B3], 1));
}
