//! Tests of the chords that have work of their own and yet lie within another chord over a longer span, in C major.

use super::{TONIC, Written, found, labelled, line};
use harmo::readers::beneath::{ChordHeard, How, decorations};
use harmo::theory::chord::Quality;

const SIXTH: Written = ("C", Quality::Major, "E", 2.0, 4);
const SUPERTONIC: Written = ("D", Quality::Minor, "F", 1.0, 3);
const DOMINANT: Written = ("G", Quality::Major, "G", 2.0, 3);
const INVERTED: Written = ("G", Quality::DominantSeventh, "B", 1.0, 2);
const SIX_FOUR: Written = ("C", Quality::Major, "G", 1.0, 4);

fn with_endings(chords: &[Written], endings: &[usize]) -> Vec<ChordHeard> {
    let mut heard = line(chords);
    endings.iter().for_each(|&ending| heard[ending].is_ending = true);
    heard
}

/// Returns the chords that lie within another over a longer span, each with that chord, by their places.
fn within(chords: &[ChordHeard]) -> Vec<(usize, usize)> {
    let is_within = |found: &(usize, usize, How)| found.2 == How::BetweenStatements;
    found(chords).into_iter().filter(is_within).map(|(chord, main, _)| (chord, main)).collect()
}

/// Returns the chord whose beginning tells that the first of the chords lies within another.
fn known_by(chords: &[ChordHeard]) -> usize {
    decorations(chords)[0].known_by
}

#[test]
fn a_tonic_goes_on_beneath_all_the_chords_that_lead_back_to_it() {
    assert_eq!(within(&line(&[TONIC, SUPERTONIC, INVERTED, TONIC])), [(1, 0), (2, 0)]);
}

#[test]
fn a_tonic_goes_on_beneath_a_dominant_in_root_position_where_no_phrase_ends() {
    assert_eq!(within(&line(&[TONIC, DOMINANT, TONIC])), [(1, 0)]);
}

#[test]
fn a_phrase_that_ends_on_the_tonic_after_a_dominant_in_root_position_closes() {
    assert_eq!(within(&with_endings(&[TONIC, SUPERTONIC, DOMINANT, TONIC], &[3])), []);
}

#[test]
fn a_phrase_that_ends_on_a_later_form_of_the_returning_tonic_closes_too() {
    assert_eq!(within(&with_endings(&[TONIC, SUPERTONIC, DOMINANT, TONIC, SIXTH], &[4])), []);
}

#[test]
fn a_phrase_that_ends_on_the_tonic_over_its_third_does_not_close() {
    assert_eq!(within(&with_endings(&[TONIC, DOMINANT, SIXTH], &[2])), [(1, 0)]);
}

#[test]
fn a_phrase_that_ends_after_an_inverted_dominant_does_not_close() {
    assert_eq!(within(&with_endings(&[TONIC, SUPERTONIC, INVERTED, TONIC], &[3])), [(1, 0), (2, 0)]);
}

#[test]
fn a_phrase_that_ends_on_a_chord_between_two_tonics_closes() {
    assert_eq!(within(&with_endings(&[TONIC, SUPERTONIC, DOMINANT, TONIC], &[2])), []);
}

#[test]
fn a_tonic_at_which_a_phrase_had_ended_goes_on_beneath_a_further_ending() {
    assert_eq!(within(&with_endings(&[TONIC, DOMINANT, TONIC], &[0, 1])), [(1, 0)]);
}

#[test]
fn a_half_cadence_after_a_tonic_at_which_a_phrase_had_ended_closes() {
    assert_eq!(within(&with_endings(&[TONIC, SUPERTONIC, DOMINANT, SIXTH], &[0, 2])), []);
}

#[test]
fn a_dominant_reached_from_the_root_of_its_own_dominant_is_a_goal() {
    let applied = ("D", Quality::Major, "D", 1.0, 2);
    let mut chords = line(&[TONIC, applied, DOMINANT, SIXTH]);
    chords[1].label = labelled(applied, Some("G"));
    assert_eq!(within(&chords), []);
}

#[test]
fn a_dominant_reached_from_its_own_inverted_dominant_is_no_goal() {
    let applied = ("D", Quality::Major, "F#", 1.0, 2);
    let mut chords = line(&[TONIC, applied, DOMINANT, SIXTH]);
    chords[1].label = labelled(applied, Some("G"));
    assert_eq!(within(&chords), [(1, 0), (2, 0)]);
}

#[test]
fn a_dominant_in_root_position_prepared_as_at_a_cadence_closes_on_the_tonic_in_root_position() {
    assert_eq!(within(&line(&[TONIC, SUPERTONIC, DOMINANT, TONIC])), []);
    assert_eq!(within(&line(&[TONIC, SUPERTONIC, SIX_FOUR, DOMINANT, TONIC])), []);
    assert_eq!(within(&line(&[TONIC, SUPERTONIC, DOMINANT, SIXTH])), [(1, 0), (2, 0)]);
}

#[test]
fn a_tonic_six_four_states_no_tonic() {
    assert_eq!(within(&line(&[TONIC, SUPERTONIC, SIX_FOUR, DOMINANT])), []);
}

#[test]
fn a_tonic_that_follows_a_six_four_on_a_stronger_beat_states_no_tonic() {
    let light = ("C", Quality::Major, "E", 1.0, 2);
    assert_eq!(within(&line(&[TONIC, SUPERTONIC, SIX_FOUR, light, DOMINANT])), []);
    assert_eq!(within(&line(&[SIX_FOUR, light, SUPERTONIC, INVERTED, TONIC])), []);
}

#[test]
fn a_tonic_stated_before_its_six_four_goes_on() {
    let (weak_six_four, light) = (("C", Quality::Major, "G", 1.0, 3), ("C", Quality::Major, "E", 1.0, 2));
    let chords = line(&[TONIC, weak_six_four, light, SUPERTONIC, INVERTED, TONIC]);
    assert_eq!(within(&chords), [(3, 2), (4, 2)]);
}

#[test]
fn a_tonic_does_not_go_on_beneath_a_chord_in_another_key() {
    let mut chords = line(&[TONIC, SUPERTONIC, INVERTED, TONIC]);
    chords[1].label.key = harmo::theory::key::Key::parse("F", "major").unwrap();
    assert_eq!(within(&chords), []);
}

#[test]
fn a_tonic_does_not_go_on_for_more_than_two_bars_without_coming_back() {
    let long = ("D", Quality::Minor, "F", 8.0, 4);
    assert_eq!(within(&line(&[TONIC, long, INVERTED, TONIC])), []);
}

#[test]
fn a_dominant_that_alternates_with_tonics_weaker_and_no_longer_than_itself_lies_within_no_tonic() {
    let tonic = ("C", Quality::Major, "C", 1.0, 2);
    let dominant = ("G", Quality::Major, "G", 2.0, 4);
    assert_eq!(within(&line(&[tonic, dominant, tonic, dominant])), []);
}

#[test]
fn a_dominant_between_two_tonics_weaker_than_itself_lies_within_the_tonic_where_they_do_not_alternate() {
    let tonic = ("C", Quality::Major, "C", 1.0, 2);
    assert_eq!(within(&line(&[tonic, ("G", Quality::Major, "G", 2.0, 4), tonic])), [(1, 0)]);
}

#[test]
fn a_dominant_does_not_decorate_a_tonic_that_was_heard_to_decorate_it() {
    let (strong, passing) = (("G", Quality::Major, "G", 2.0, 4), ("C", Quality::Major, "C", 1.0, 2));
    let chords = line(&[strong, passing, strong, ("C", Quality::Major, "C", 4.0, 4)]);
    assert_eq!(found(&chords), [(1, 0, How::IncompleteNeighbor)]);
}

#[test]
fn a_tonic_is_known_to_go_on_beneath_an_inverted_dominant_once_it_comes_back() {
    assert_eq!(known_by(&line(&[TONIC, SUPERTONIC, INVERTED, TONIC, SIXTH, SUPERTONIC])), 3);
}

#[test]
fn a_tonic_is_known_to_go_on_beneath_a_dominant_in_root_position_once_the_returning_tonic_is_over() {
    assert_eq!(known_by(&line(&[TONIC, DOMINANT, TONIC, SIXTH, SUPERTONIC])), 4);
}

#[test]
fn a_tonic_that_comes_back_last_is_known_to_go_on_once_the_music_is_over() {
    assert_eq!(known_by(&line(&[TONIC, DOMINANT, TONIC])), 3);
}

const FOURTH: Written = ("F", Quality::Major, "F", 2.0, 4);
const FOURTH_OVER_THIRD: Written = ("F", Quality::Major, "A", 1.0, 3);

#[test]
fn a_dominant_that_steps_from_the_subdominant_to_its_sixth_chord_lies_within_the_subdominant() {
    let passing = ("G", Quality::Major, "G", 1.0, 2);
    assert_eq!(within(&line(&[FOURTH, passing, FOURTH_OVER_THIRD])), [(1, 0)]);
}

#[test]
fn a_dominant_on_as_strong_a_beat_as_the_subdominant_does_not_lie_within_it() {
    let dominant = ("G", Quality::Major, "G", 1.0, 4);
    assert_eq!(within(&line(&[FOURTH, dominant, FOURTH_OVER_THIRD])), []);
}

#[test]
fn a_dominant_that_leaps_back_to_the_subdominant_does_not_lie_within_it() {
    let dominant = ("G", Quality::Major, "D", 1.0, 2);
    assert_eq!(within(&line(&[FOURTH, dominant, FOURTH_OVER_THIRD])), []);
}

#[test]
fn a_supertonic_between_two_dominants_lies_within_the_dominant() {
    assert_eq!(within(&line(&[DOMINANT, SUPERTONIC, DOMINANT])), [(1, 0)]);
}

#[test]
fn a_supertonic_longer_than_the_dominant_before_it_does_not_lie_within_the_dominant() {
    let long = ("D", Quality::Minor, "F", 3.0, 3);
    assert_eq!(within(&line(&[DOMINANT, long, DOMINANT])), []);
}

#[test]
fn a_supertonic_that_leads_from_an_inverted_dominant_to_one_in_root_position_does_not_lie_within_it() {
    assert_eq!(within(&line(&[INVERTED, SUPERTONIC, DOMINANT])), []);
}

#[test]
fn an_augmented_sixth_between_two_dominants_lies_within_the_dominant() {
    let augmented = ("F#", Quality::ItalianSixth, "Ab", 1.0, 2);
    assert_eq!(within(&line(&[DOMINANT, augmented, DOMINANT])), [(1, 0)]);
}

#[test]
fn a_chord_applied_to_the_dominant_between_two_dominants_lies_within_the_dominant() {
    let applied = ("D", Quality::DominantSeventh, "D", 1.0, 2);
    let mut chords = line(&[DOMINANT, applied, DOMINANT]);
    chords[1].label = labelled(applied, Some("G"));
    assert_eq!(within(&chords), [(1, 0)]);
}

#[test]
fn a_submediant_between_two_dominants_does_not_lie_within_the_dominant() {
    assert_eq!(within(&line(&[DOMINANT, ("A", Quality::Minor, "A", 1.0, 2), DOMINANT])), []);
}

#[test]
fn a_supertonic_at_which_a_phrase_ends_does_not_lie_within_the_dominant() {
    assert_eq!(within(&with_endings(&[DOMINANT, SUPERTONIC, DOMINANT], &[1])), []);
}
