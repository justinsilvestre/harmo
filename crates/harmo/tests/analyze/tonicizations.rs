//! End-to-end tests of the tonicizations in the analysis document.
//!
//! The applied-dominant fixture is in C, with V65/V on the first half of measure 3: a tonicization of V within C.
//! The tonicization fixture turns to G, which is confirmed and stays: its main line modulates there, once the music has been heard
//! as far as the cadence in G in measure 6. Two bars after the turn, the last cadence heard is the one in C in measure 4.

use crate::common::{analyze_fixture_with, fixture_document};
use harmo::offers::config::OfferConfig;
use serde_json::{Value, json};

fn top() -> Vec<Value> {
    fixture_document("applied_dominant")["tonicizations"]["top"].as_array().unwrap().clone()
}

#[test]
fn a_modulation_to_a_key_that_stays_is_not_a_tonicization() {
    let to_the_end = OfferConfig { settled_lag: 100.0, ..OfferConfig::default() };
    let document = serde_json::to_value(analyze_fixture_with("tonicization", to_the_end).output).unwrap();
    assert_eq!(document["tonicizations"]["top"], json!([]));
}

#[test]
fn an_applied_dominant_and_the_tonic_it_reaches_tonicize_the_dominant_within_the_key() {
    let turn = &top()[0];
    let named = [&turn["home"], &turn["key"], &turn["degree"], &turn["notation"]];
    assert_eq!(named, [&json!("C"), &json!("G"), &json!("V"), &json!("applied_chords")]);
}

#[test]
fn a_tonicization_covers_its_chords_from_the_first_to_the_end_of_the_last() {
    let turn = &top()[0];
    assert_eq!([&turn["start"], &turn["last"], &turn["end"]], [&json!(8.0), &json!(8.0), &json!(10.0)]);
}

#[test]
fn a_tonicization_lies_inside_spans_of_the_key_around_it() {
    let document = fixture_document("applied_dominant");
    let turn = &document["tonicizations"]["top"][0];
    let (first, last) = (turn["spans"][0].as_u64().unwrap(), turn["spans"][1].as_u64().unwrap());
    let keys: Vec<&Value> =
        (first..=last).map(|span| &document["segments"][span as usize]["reading"]["key"]).collect();
    assert!(keys.iter().all(|key| **key == turn["home"]));
}

#[test]
fn the_listener_hears_an_applied_chord_as_a_tonicization_while_it_sounds() {
    assert_eq!(top()[0]["heard"]["time"], json!(8.0));
}

#[test]
fn the_trace_names_the_rule_that_found_the_tonicization() {
    assert_eq!(top()[0]["trace"][0]["rule"], json!("tonicization.applied_chords"));
}

#[test]
fn a_tonicization_that_the_main_line_keeps_is_held_to_the_last_moment() {
    let document = fixture_document("applied_dominant");
    let top = &document["tonicizations"]["top"][0];
    let held = document["tonicizations"]["held"].as_array().unwrap();
    let kept = held.iter().find(|turn| turn["start"] == top["start"] && turn["last"] == top["last"]).unwrap();
    let last_moment = document["slices"].as_array().unwrap().len() - 1;
    assert_eq!(kept["moments"].as_array().unwrap().last().unwrap()[1], json!(last_moment));
}
