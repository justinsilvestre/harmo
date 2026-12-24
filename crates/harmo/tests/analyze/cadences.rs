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

/// The dominant of measure 3 sounds with its seventh and goes on to the tonic, so no half cadence is offered on it.
#[test]
fn only_the_authentic_cadence_in_measure_four_is_offered() {
    let (document, _) = analyze_cadence();
    let offered = document["cadences"]["offered"].as_array().unwrap();
    let named: Vec<_> = offered.iter().map(|c| (&c["kind"], &c["key"], &c["measure"])).collect();
    assert_eq!(named, vec![(&"PAC".into(), &"C".into(), &"4".into())]);
}
