//! Key changes offered once, with the places where the new key may begin.

use crate::common::analyze_fixture;
use harmo::engine::model::KeyHypothesisId;
use harmo::heard::Heard;
use harmo::offers::offered::key_changes::{Turn, joined, turns};
use harmo::theory::key::{Key, Mode};

const C: Key = Key { tonic: 0, mode: Mode::Major };
const G: Key = Key { tonic: 1, mode: Mode::Major };

/// A turn from C to G at slice `at`, by histories that come to the same state as those that turn at `together`.
fn to_g(at: usize, together: &[usize]) -> Turn {
    let none = KeyHypothesisId::NONE;
    Turn { from: C, to: G, at, together: together.to_vec(), hearers: vec![0], through: (none, none) }
}

fn ranges(turns: Vec<Turn>) -> Vec<(usize, usize)> {
    joined(turns).iter().map(|change| (change.first, change.last)).collect()
}

#[test]
fn turns_whose_histories_come_to_one_state_are_one_change() {
    assert_eq!(ranges(vec![to_g(2, &[2, 3]), to_g(3, &[3, 5]), to_g(5, &[5])]), vec![(2, 5)]);
}

#[test]
fn turns_whose_histories_stay_apart_are_two_changes() {
    assert_eq!(ranges(vec![to_g(2, &[2]), to_g(5, &[5])]), vec![(2, 2), (5, 5)]);
}

#[test]
fn a_turn_back_is_a_change_of_its_own() {
    let back = Turn { from: G, to: C, ..to_g(3, &[3]) };
    assert_eq!(ranges(vec![to_g(2, &[2, 3]), back]), vec![(2, 2), (3, 3)]);
}

/// The fixture turns from C to G in measure 3.
#[test]
fn the_modulation_of_a_piece_is_heard_where_the_new_key_begins() {
    let analyzed = analyze_fixture("modulation");
    let moments = Heard::moments(&analyzed.analysis, &analyzed.slices, analyzed.config.settled_lag);
    let heard = moments.flat_map(|heard| turns(&heard, &analyzed.config));
    let first = heard.into_iter().find(|turn| (turn.from, turn.to) == (C, G)).expect("a turn to G");
    assert_eq!(analyzed.slices[first.at].measure, 2);
}

#[test]
fn a_turn_is_not_told_before_two_bars_more_are_heard() {
    let analyzed = analyze_fixture("modulation");
    let mut moments = Heard::moments(&analyzed.analysis, &analyzed.slices, 2.0).take(8);
    assert!(moments.all(|heard| turns(&heard, &analyzed.config).is_empty()));
}
