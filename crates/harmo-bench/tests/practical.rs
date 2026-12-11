//! Tests of `harmo_bench::practical`.

mod chord;
mod key;
mod layers;

use harmo_bench::equivalence::Credit;
use harmo_bench::practical::chord::ChordVerdict;
use harmo_bench::practical::key::KeyVerdict;
use harmo_bench::practical::{CATEGORIES, Category, Kind, combine, credited_kind};

#[test]
fn an_unexplained_key_leaves_the_frame_unexplained_whatever_the_chord() {
    assert_eq!(combine(KeyVerdict::Unexplained, ChordVerdict::Same, true), Kind::UnexplainedKey);
}

#[test]
fn a_defensible_key_with_an_unexplained_chord_is_unexplained() {
    assert_eq!(combine(KeyVerdict::Placement, ChordVerdict::Unexplained, true), Kind::UnexplainedChord);
}

#[test]
fn a_key_and_a_chord_that_each_differ_by_an_open_question_are_unexplained_together() {
    assert_eq!(combine(KeyVerdict::Tonicization, ChordVerdict::Bass, true).category(), Category::Unexplained);
}

#[test]
fn a_key_and_a_chord_that_each_differ_were_defensible_together_before_the_refinement() {
    assert_eq!(combine(KeyVerdict::Tonicization, ChordVerdict::Bass, false), Kind::KeyAndChord);
}

#[test]
fn the_relative_key_confirmed_by_a_cadence_with_the_experts_chord_is_defensible() {
    assert_eq!(combine(KeyVerdict::Relative, ChordVerdict::Same, true).category(), Category::Defensible);
}

#[test]
fn the_other_mode_with_the_experts_chord_differs_by_a_tendency() {
    assert_eq!(combine(KeyVerdict::Parallel, ChordVerdict::Same, true).category(), Category::Tendency);
}

#[test]
fn the_same_key_and_chord_under_another_numeral_differs_by_a_tendency() {
    assert_eq!(combine(KeyVerdict::Same, ChordVerdict::Same, true).category(), Category::Tendency);
}

#[test]
fn a_respelled_key_does_not_stop_the_chord_from_being_judged_by_its_relation() {
    assert_eq!(combine(KeyVerdict::Respelled, ChordVerdict::Bass, true), Kind::ChordBass);
}

#[test]
fn another_chord_that_fits_as_well_has_no_source() {
    assert_eq!(combine(KeyVerdict::Same, ChordVerdict::Fit, true).category(), Category::Unexplained);
}

#[test]
fn an_implied_harmony_where_the_notes_state_no_chord_is_defensible() {
    assert_eq!(combine(KeyVerdict::Same, ChordVerdict::Implied, true).category(), Category::Defensible);
}

#[test]
fn a_relation_that_no_source_supports_is_unexplained() {
    assert_eq!(credited_kind(Credit::Timing).category(), Category::Unexplained);
}

#[test]
fn a_convention_of_notation_is_written_differently() {
    assert_eq!(credited_kind(Credit::SixFour).category(), Category::Rewritten);
}

#[test]
fn an_open_question_on_the_whole_label_is_defensible() {
    assert_eq!(credited_kind(Credit::Seventh).category(), Category::Defensible);
}

#[test]
fn only_the_first_three_categories_are_acceptable() {
    let acceptable: Vec<bool> = CATEGORIES.iter().map(|c| c.is_acceptable()).collect();
    assert_eq!(acceptable, [true, true, true, false, false]);
}
