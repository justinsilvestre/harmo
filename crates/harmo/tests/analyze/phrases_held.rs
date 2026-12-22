//! End-to-end tests of the held phrase endings in the analysis document.

use crate::common::{fixture_document, held_at_last_moment, list};
use serde_json::Value;

fn index(value: &Value) -> u64 {
    value.as_u64().unwrap()
}

/// The first and last slices of every run of moments of every held ending, flattened in document order.
fn run_bounds(document: &Value) -> Vec<u64> {
    let bounds = |ending: &Value| -> Vec<u64> {
        list(ending, "moments").iter().flat_map(|run| [index(&run[0]), index(&run[1])]).collect()
    };
    list(&document["phrases"], "held").iter().flat_map(bounds).collect()
}

#[test]
#[ignore = "flipped by the rejected trial of a kept chord that never came back (chg-kept)"]
fn the_endings_held_after_the_last_slice_are_those_of_the_top_division() {
    let document = fixture_document("cadence");
    let slice = |ending: &Value| index(&ending["slice"]);
    let held: Vec<u64> = held_at_last_moment(&document, "phrases").into_iter().map(slice).collect();
    let top: Vec<u64> = list(&document["phrases"], "top").iter().map(slice).collect();
    assert_eq!(held, top);
}

#[test]
fn held_endings_are_in_time_order() {
    let document = fixture_document("cadence");
    let slices: Vec<u64> = list(&document["phrases"], "held").iter().map(|e| index(&e["slice"])).collect();
    assert!(slices.is_sorted_by(|a, b| a < b));
}

#[test]
fn the_runs_of_an_ending_are_in_order_and_apart() {
    let document = fixture_document("cadence");
    let is_ordered = |ending: &Value| {
        let runs = list(ending, "moments");
        runs.iter().all(|run| index(&run[0]) <= index(&run[1]))
            && runs.windows(2).all(|pair| index(&pair[0][1]) + 1 < index(&pair[1][0]))
    };
    assert!(list(&document["phrases"], "held").iter().all(is_ordered));
}

#[test]
fn every_run_lies_within_the_slices() {
    let document = fixture_document("cadence");
    let count = list(&document, "slices").len() as u64;
    assert!(run_bounds(&document).iter().all(|&bound| bound < count));
}

#[test]
fn no_ending_is_held_before_its_own_slice_has_sounded() {
    let document = fixture_document("cadence");
    let is_causal = |ending: &Value| index(&list(ending, "moments")[0][0]) >= index(&ending["slice"]);
    assert!(list(&document["phrases"], "held").iter().all(is_causal));
}

#[test]
fn the_fixture_holds_an_ending() {
    let document = fixture_document("cadence");
    assert!(!list(&document["phrases"], "held").is_empty());
}
