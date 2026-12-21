//! End-to-end tests of the slices, the moments and the held cadences in the analysis document.

use crate::common::{fixture_document, held_at_last_moment, list, segments_held_after};
use serde_json::{Value, json};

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
fn the_committed_key_is_given_from_the_first_slice() {
    let document = fixture_document("cadence");
    let first = &list(&document, "committed_keys")[0];
    assert_eq!(json!([first["slice"], first["key"] == first["leading_key"]]), json!([0, true]));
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

/// The leading key is that of the first reading offered for the span, at the moment of the offering beam; the
/// readings offered are in the order the comparisons give (`offers::order`), not that of the states held.
#[test]
fn the_first_reading_offered_gives_each_span_its_leading_key() {
    let document = fixture_document("cadence");
    let leading = |span: &Value| span["key_status"]["leading_key"].clone();
    let first = |span: &Value| span["offered"]["joint"][0]["reading"]["key"].clone();
    let spans = list(&document, "segments");
    assert_eq!(spans.iter().map(first).collect::<Vec<_>>(), spans.iter().map(leading).collect::<Vec<_>>());
}

#[test]
fn the_cadences_held_at_the_last_moment_are_those_of_the_top_reading() {
    let document = fixture_document("cadence");
    let place = |c: &&Value| json!([c["kind"], c["key"], c["slice"]]);
    let held: Vec<Value> = held_at_last_moment(&document, "cadences").iter().map(place).collect();
    let top: Vec<Value> = list(&document["cadences"], "top").iter().map(|c| place(&c)).collect();
    assert_eq!(held, top);
}
