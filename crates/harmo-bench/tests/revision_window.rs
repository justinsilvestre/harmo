use harmo::engine::hypothesis::{Hypothesis, HypothesisId};
use harmo::engine::layers::Store;
use harmo::engine::model::ChordHypothesisId;
use harmo::engine::model::Function;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::{Config, analyze};
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo::theory::key::Key;
use harmo_bench::revision_window::*;
use std::path::Path;

/// A store with one slice for each entry of `parents`,
/// each hypothesis given by the index of its parent in the store.
fn store(parents: &[&[Option<u32>]]) -> Store<Function, ChordHypothesisId> {
    let mut store = Store::new();
    for slice in parents {
        store.begin_slice();
        for parent in *slice {
            let parent = parent.map_or(HypothesisId::NONE, HypothesisId::new);
            let unit = Function::diatonic(Key::parse("C", "major").unwrap());
            store.push(Hypothesis {
                parent,
                previous: parent,
                reads: HypothesisId::NONE,
                unit,
                score: 0.0,
                admitted: None,
            });
        }
    }
    store
}

fn ids(indices: &[u32]) -> Vec<KeyHypothesisId> {
    indices.iter().map(|&i| HypothesisId::new(i)).collect()
}

#[test]
fn final_hypotheses_meet_where_their_parents_converge() {
    // Slice 0 holds hypothesis 0; slice 1 holds 1 and 2, both after 0; slice 2 holds 3 after 1 and 4 after 2.
    let store = store(&[&[None], &[Some(0), Some(0)], &[Some(1), Some(2)]]);
    assert_eq!(common_ancestor(&store, &ids(&[3, 4]), 2), Some(CommonAncestor::At(0)));
}

#[test]
fn a_single_final_hypothesis_is_its_own_common_ancestor() {
    let store = store(&[&[None], &[Some(0), Some(0)]]);
    assert_eq!(common_ancestor(&store, &ids(&[1]), 1), Some(CommonAncestor::At(1)));
}

#[test]
fn final_hypotheses_from_different_first_hypotheses_have_no_common_ancestor() {
    let store = store(&[&[None, None], &[Some(0), Some(1)]]);
    assert_eq!(common_ancestor(&store, &ids(&[2, 3]), 1), Some(CommonAncestor::None));
}

#[test]
fn no_final_hypotheses_leave_nothing_to_report() {
    let store = store(&[&[None]]);
    assert_eq!(common_ancestor(&store, &[], 0), None);
}

#[test]
fn the_window_of_a_piece_lies_within_the_piece() {
    let score =
        read_score(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/cadence.musicxml")))
            .unwrap();
    let slices = slice_score(&score);
    let rules = RuleSet::new(default_rules(), &Weights::new()).unwrap();
    let window = revision_window(&analyze(&slices, &rules, &Config::default()), &slices).unwrap();
    assert!((0.0..=score.end()).contains(&window));
}
