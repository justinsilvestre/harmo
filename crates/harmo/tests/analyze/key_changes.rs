//! End-to-end tests of the key changes and pivot chords in the analysis document.
//!
//! The modulation fixture is in C for four measures and in G for four more.
//! The readings offered hear it move from C to G through a chord common to both keys.

use crate::common::{fixture_document, held_at_last_moment, list};
use serde_json::{Value, json};

#[test]
fn a_modulation_through_a_common_chord_names_it_in_both_keys() {
    let document = fixture_document("modulation");
    let pivots =
        list(&document["key_changes"], "offered").iter().filter_map(|c| c["pivot"]["label"].as_str());
    let in_both = |label: &str| {
        label.split_once(" = ").is_some_and(|(c, g)| c.starts_with("C: ") && g.starts_with("G: "))
    };
    assert!(pivots.into_iter().any(in_both));
}

#[test]
fn the_listener_hears_the_pivot_from_the_first_moment_the_line_has_it() {
    let document = fixture_document("modulation");
    let change = &document["key_changes"]["top"][0];
    let held = list(&document["key_changes"], "held");
    let same = held.iter().find(|held| held["pivot"] == change["pivot"]).unwrap();
    assert_eq!(change["heard"]["slice"], same["moments"][0][0]);
}

#[test]
fn the_key_changes_held_at_the_last_moment_are_those_of_the_main_line() {
    let document = fixture_document("modulation");
    let labels =
        |changes: Vec<&Value>| changes.iter().map(|c| c["pivot"]["label"].clone()).collect::<Vec<_>>();
    let held = held_at_last_moment(&document, "key_changes");
    let top = document["key_changes"]["top"].as_array().unwrap().iter().collect();
    assert_eq!(labels(held), labels(top));
}

#[test]
fn a_piece_in_one_key_has_no_key_changes() {
    assert_eq!(fixture_document("cadence")["key_changes"]["top"], json!([]));
}

#[test]
fn the_rule_catalog_cites_the_sources_of_the_pivot_chord() {
    let document = fixture_document("cadence");
    let rules = document["rules"].as_array().unwrap();
    let pivot = rules.iter().find(|rule| rule["id"] == "modulation.pivot_chord").unwrap();
    assert_eq!(pivot["citations"][1]["source"], "kostka2023");
}
