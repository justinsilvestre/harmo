//! End-to-end tests of the cadences in the analysis document.

use crate::common::analyze_fixture;
use harmo::offers::main_line::events::judgments_of;
use harmo::offers::main_line::main_line;
use serde_json::Value;

/// The cadence fixture's analysis document as JSON, and the slices of the cadences the bench detects.
fn analyze_cadence() -> (Value, Vec<usize>) {
    let analyzed = analyze_fixture("cadence");
    let line = main_line(&analyzed.analysis, &analyzed.slices, &analyzed.config);
    let detected = judgments_of(&line, &analyzed.slices, analyzed.config.offer_lag);
    (serde_json::to_value(&analyzed.output).unwrap(), detected.iter().map(|j| j.cadence().slice).collect())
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
fn the_half_cadence_in_measure_three_is_offered() {
    let (document, _) = analyze_cadence();
    let cadence = &document["cadences"]["offered"][0];
    assert_eq!(
        (&cadence["kind"], &cadence["key"], &cadence["measure"]),
        (&"HC".into(), &"C".into(), &"3".into())
    );
}
