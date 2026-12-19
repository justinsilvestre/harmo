mod ranking;

use harmo::engine::hypothesis::{Hypothesis, HypothesisId};
use harmo::engine::layers::*;

/// A store of five hypotheses: two stored at slice 0, none at slice 1 and three at slice 2.
fn store() -> Store<(), ()> {
    let none = HypothesisId::NONE;
    let hypothesis =
        Hypothesis { parent: none, previous: none, reads: (), unit: (), score: 0.0, admitted: None };
    let mut store = Store::new();
    for count in [2, 0, 3] {
        store.begin_slice();
        (0..count).for_each(|_| _ = store.push(hypothesis));
    }
    store
}

#[test]
fn a_slice_ranks_the_hypotheses_stored_at_it() {
    assert_eq!(store().ranking(0).unwrap().iter().map(|h| h.0).collect::<Vec<_>>(), vec![0, 1]);
}

#[test]
fn a_slice_at_which_nothing_was_stored_ranks_nothing() {
    assert!(store().ranking(1).unwrap().is_empty());
}

#[test]
fn the_last_slice_ranks_the_hypotheses_up_to_the_end_of_the_store() {
    assert_eq!(store().ranking(2).unwrap().len(), 3);
}

#[test]
fn a_slice_the_store_does_not_hold_has_no_ranking() {
    assert!(store().ranking(3).is_none());
}

#[test]
fn a_store_gives_a_ranking_for_every_slice() {
    assert_eq!(store().rankings().count(), 3);
}
