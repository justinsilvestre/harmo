//! End-to-end tests of the slices, the moments and the held cadences in the analysis document.

use crate::common::{fixture_document, held_at_last_moment, list, segments_held_after};
use serde_json::{Value, json};

/// Returns the reading that the reading held after the slice `at` gives the time `time`.
fn reading_of_time(document: &Value, at: usize, time: f64) -> Value {
    let held = segments_held_after(document, at);
    let covers = |segment: &&Value| segment["start"].as_f64().unwrap() <= time;
    held.iter().rfind(covers).unwrap()["reading"].clone()
}

#[test]
fn the_document_times_every_slice() {
    let document = fixture_document("cadence");
    assert_eq!(list(&document, "slices")[1], json!({"start": 4.0, "end": 8.0, "measure": "2"}));
}

#[test]
fn every_slice_has_a_moment() {
    let document = fixture_document("cadence");
    assert_eq!(list(&document, "moments").len(), list(&document, "slices").len());
}

#[test]
fn the_last_moment_rebuilds_the_spans_of_the_top_reading() {
    let document = fixture_document("cadence");
    let span = |s: &Value| json!({"start": s["start"], "end": s["end"], "reading": s["reading"]});
    let spans: Vec<Value> = list(&document, "segments").iter().map(span).collect();
    let held = segments_held_after(&document, list(&document, "slices").len() - 1);
    assert_eq!(held.iter().map(span).collect::<Vec<_>>(), spans);
}

#[test]
fn every_listed_segment_gives_the_rules_behind_it_as_held_then() {
    let document = fixture_document("cadence");
    let listed = list(&document, "moments").iter().flat_map(|moment| list(moment, "segments"));
    assert!(listed.into_iter().all(|segment| segment["trace"].is_array()));
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn the_committed_key_is_given_from_the_first_slice() {
    let document = fixture_document("cadence");
    let first = &list(&document, "committed_keys")[0];
    assert_eq!(json!([first["slice"], first["key"], first["leading_key"]]), json!([0, "C", "C"]));
}

#[test]
fn a_stretch_of_the_committed_key_is_known_once_its_beam_slice_is_heard() {
    let document = fixture_document("cadence");
    let stretches = list(&document, "committed_keys");
    assert!(stretches.iter().all(|s| s["beam_slice"].as_u64() >= s["slice"].as_u64()));
}

#[test]
fn a_held_start_is_not_the_start_of_a_span() {
    let document = fixture_document("cadence");
    let span_starts: Vec<&Value> = list(&document, "segments").iter().map(|s| &s["start"]).collect();
    assert!(list(&document, "held_starts").iter().all(|held| !span_starts.contains(&&held["start"])));
}

#[test]
fn the_moment_of_the_offering_beam_gives_each_span_its_leading_reading() {
    let document = fixture_document("cadence");
    let leading = |span: &Value| span["key_status"]["leading_reading"].clone();
    let rebuilt = |span: &Value| {
        let beam_slice = span["offered"]["beam_slice"].as_u64().unwrap() as usize;
        reading_of_time(&document, beam_slice, span["start"].as_f64().unwrap())
    };
    let spans = list(&document, "segments");
    assert_eq!(spans.iter().map(rebuilt).collect::<Vec<_>>(), spans.iter().map(leading).collect::<Vec<_>>());
}

#[test]
fn the_cadences_held_at_the_last_moment_are_those_of_the_top_reading() {
    let document = fixture_document("cadence");
    let place = |c: &&Value| json!([c["kind"], c["key"], c["slice"]]);
    let held: Vec<Value> = held_at_last_moment(&document, "cadences").iter().map(place).collect();
    let top: Vec<Value> = list(&document["cadences"], "top").iter().map(|c| place(&c)).collect();
    assert_eq!(held, top);
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn a_cadence_is_held_from_the_moment_that_judges_it() {
    let document = fixture_document("cadence");
    let cadence = &list(&document["cadences"], "held")[0];
    assert_eq!(cadence["moments"], json!([[3, 3]]));
}
