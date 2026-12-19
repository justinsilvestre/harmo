//! End-to-end tests of the rule traces in the analysis document.

use crate::common::{fixture_document, list};
use serde_json::Value;

/// Returns the rules that the traces of the first-ranked events of a section (such as "cadences") name.
fn rules_traced(document: &Value, section: &str) -> Vec<Value> {
    let traces = list(&document[section], "top").iter().flat_map(|event| list(event, "trace"));
    traces.map(|finding| finding["rule"].clone()).collect()
}

#[test]
#[ignore = "expects the reading ranked first by score; stage 1b decides what replaces it"]
fn every_rule_a_trace_names_is_in_the_catalog() {
    let is_catalogued = |name: &str, section: &str| {
        let document = fixture_document(name);
        let catalog: Vec<&Value> = list(&document, "rules").iter().map(|rule| &rule["id"]).collect();
        let traced = rules_traced(&document, section);
        !traced.is_empty() && traced.iter().all(|rule| catalog.contains(&rule))
    };
    assert!(is_catalogued("cadence", "cadences") && is_catalogued("modulation", "tonicizations"));
}
