//! End-to-end tests of the cadences in the analysis document.

use crate::common::analyze_fixture;
use harmo::readers::cadence::reader::cadences_top;
use serde_json::Value;

/// The cadence fixture's analysis document as JSON, and the slices of the cadences the bench detects.
fn analyze_cadence() -> (Value, Vec<usize>) {
    let analyzed = analyze_fixture("cadence");
    let detected = cadences_top(&analyzed.analysis, &analyzed.slices, analyzed.config.offer_lag);
    (serde_json::to_value(&analyzed.output).unwrap(), detected.iter().map(|c| c.slice).collect())
}

fn first_cadence(document: &Value) -> &Value {
    &document["cadences"]["top"][0]
}

#[test]
fn the_document_lists_the_cadences_the_bench_detects() {
    let (document, detected) = analyze_cadence();
    let slices: Vec<usize> = document["cadences"]["top"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["slice"].as_u64().unwrap() as usize)
        .collect();
    assert_eq!(slices, detected);
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn the_final_cadence_is_a_pac_in_c_in_measure_four() {
    let (document, _) = analyze_cadence();
    let cadence = first_cadence(&document);
    assert_eq!(
        (&cadence["kind"], &cadence["key"], &cadence["measure"]),
        (&"PAC".into(), &"C".into(), &"4".into())
    );
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn the_cadence_names_its_chords_by_role() {
    let (document, _) = analyze_cadence();
    let chords: Vec<(&str, &str)> = first_cadence(&document)["chords"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["role"].as_str().unwrap(), c["figure"].as_str().unwrap()))
        .collect();
    assert_eq!(chords, vec![("preceding", "IV"), ("dominant", "V7"), ("arrival", "I")]);
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn no_cadence_is_offered_as_an_alternative_below_the_cadence() {
    let (document, _) = analyze_cadence();
    let alternative = &first_cadence(&document)["alternatives"][0];
    assert!(alternative["cadence"].is_null() && alternative["score_gap"].as_f64().unwrap() > 0.0);
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn no_cadence_carries_the_finding_of_the_rule_that_rejected_one() {
    let (document, _) = analyze_cadence();
    let alternative = &first_cadence(&document)["alternatives"][0];
    assert!(alternative["trace"][0]["rule"].as_str().unwrap().starts_with("cadence."));
}
