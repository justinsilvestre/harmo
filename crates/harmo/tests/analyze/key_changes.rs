//! End-to-end tests of the key changes and pivot chords in the analysis document.
//!
//! The modulation fixture is in C for four measures and in G for four more.
//! Its first-ranked reading begins G with the dominant seventh of measure 5, after the C major triad that ends measure 4.

use crate::common::{fixture_document, held_at_last_moment, segments_held_after};
use serde_json::{Value, json};

/// Returns the keys that the reading held after the slice `at` gives each of its segments, in order.
fn keys_held_after(document: &Value, at: usize) -> Vec<String> {
    let held = segments_held_after(document, at);
    held.iter().map(|segment| segment["reading"]["key"].as_str().unwrap().to_string()).collect()
}

/// The only key change of the modulation fixture's first-ranked reading.
fn modulation() -> Value {
    fixture_document("modulation")["key_changes"]["top"][0].clone()
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn a_modulation_through_a_common_chord_names_it_in_both_keys() {
    assert_eq!(modulation()["pivot"]["label"], "C: I = G: IV");
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn the_pivot_is_the_chord_before_the_first_chord_of_the_new_key_alone() {
    let trace: Vec<Value> =
        modulation()["trace"].as_array().unwrap().iter().map(|f| f["found"].clone()).collect();
    assert_eq!(
        trace,
        vec![
            json!("V7 in G (DMm7) is the first chord read in G that does not belong to both C and G"),
            json!("the chord before it, CM, belongs to both keys: I in C and IV in G"),
        ]
    );
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn the_pivot_span_is_the_span_of_the_pivot_chord() {
    let document = fixture_document("modulation");
    let change = &document["key_changes"]["top"][0];
    let span = &document["segments"][change["pivot_span"].as_u64().unwrap() as usize];
    assert_eq!(span["start"], change["pivot"]["time"]);
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn the_span_keeps_its_single_reading_of_the_pivot_chord() {
    let document = fixture_document("modulation");
    let change = &document["key_changes"]["top"][0];
    let span = &document["segments"][change["pivot_span"].as_u64().unwrap() as usize];
    assert_eq!(json!([span["reading"]["key"], span["reading"]["figure"]]), json!(["C", "I"]));
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn the_double_label_names_the_chord_as_its_span_does() {
    let document = fixture_document("modulation");
    let change = &document["key_changes"]["top"][0];
    let reading = &document["segments"][change["pivot_span"].as_u64().unwrap() as usize]["reading"];
    let named = format!("{}: {}", reading["key"].as_str().unwrap(), reading["figure"].as_str().unwrap());
    assert!(change["pivot"]["label"].as_str().unwrap().split(" = ").any(|side| side == named));
}

#[test]
fn the_listener_hears_the_pivot_from_the_first_moment_the_reading_held_has_it() {
    let document = fixture_document("modulation");
    let first_moment = document["key_changes"]["held"][0]["moments"][0][0].clone();
    assert_eq!(document["key_changes"]["top"][0]["heard"]["slice"], first_moment);
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn before_that_moment_the_reading_held_has_not_left_the_old_key() {
    let document = fixture_document("modulation");
    let heard = document["key_changes"]["top"][0]["heard"]["slice"].as_u64().unwrap() as usize;
    assert!(keys_held_after(&document, heard - 1).iter().all(|key| key == "C"));
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn at_that_moment_the_reading_held_has_the_new_key() {
    let document = fixture_document("modulation");
    let heard = document["key_changes"]["top"][0]["heard"]["slice"].as_u64().unwrap() as usize;
    assert_eq!(keys_held_after(&document, heard).last().unwrap(), "G");
}

#[test]
fn the_key_changes_held_at_the_last_moment_are_those_of_the_top_reading() {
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
