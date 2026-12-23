use harmo_bench::judging_point::JudgingPoint::{End, TwoBars};
use harmo_bench::report::RunRecord;
use harmo_bench::run_comparison::*;
use std::collections::BTreeMap;

fn map(entries: &[(&str, f64)]) -> BTreeMap<String, f64> {
    entries.iter().map(|(name, value)| (name.to_string(), *value)).collect()
}

fn run(settings: &[(&str, f64)], pieces: &[&str]) -> RunRecord {
    let pieces = pieces.iter().map(|id| serde_json::json!({"id": id, "frames": 1, "seconds": 0.0})).collect();
    let json = serde_json::json!({"label": "before", "timestamp": 0, "seconds": 0.0, "settings": map(settings),
        "weights": {}, "sets": [], "pieces": serde_json::Value::Array(pieces)});
    serde_json::from_value(json).unwrap()
}

fn compared(before: &RunRecord, settings: &BTreeMap<String, f64>, pieces: &[&'static str]) -> RunComparison {
    let empty_switches = BTreeMap::new();
    let empty_params = BTreeMap::new();
    let now = ThisRun {
        settings,
        switches: &empty_switches,
        params: &empty_params,
        sets: &[],
        pieces: pieces.to_vec(),
    };
    RunComparison::new(before, &now)
}

#[test]
fn a_different_settled_lag_makes_the_second_check_not_comparable() {
    let before = run(&[("settled_lag", 2.0)], &["a"]);
    let comparison = compared(&before, &map(&[("settled_lag", 8.0)]), &["a"]);
    assert_eq!(comparison.reasons_not_comparable(TwoBars), vec!["settled_lag: 2 before, 8 now"]);
}

#[test]
fn a_different_settled_lag_leaves_the_figures_judged_at_the_end_comparable() {
    let before = run(&[("settled_lag", 2.0)], &["a"]);
    let comparison = compared(&before, &map(&[("settled_lag", 8.0)]), &["a"]);
    assert!(comparison.reasons_not_comparable(End).is_empty());
}

#[test]
fn a_different_engine_setting_is_listed_but_leaves_runs_comparable() {
    let before = run(&[("safety_stop", 1000.0)], &["a"]);
    let comparison = compared(&before, &map(&[("safety_stop", 2000.0)]), &["a"]);
    assert!(comparison.reasons_not_comparable(End).is_empty() && comparison.settings.len() == 1);
}

#[test]
fn an_equivalence_left_out_in_one_run_makes_runs_not_comparable() {
    let before = run(&[], &["a"]);
    let comparison = compared(&before, &map(&[("without_equivalence_bass", 1.0)]), &["a"]);
    assert_eq!(comparison.reasons_not_comparable(End).len(), 1);
}

#[test]
fn a_judging_setting_the_previous_run_did_not_record_is_listed_but_not_judged_a_difference() {
    let before = run(&[], &["a"]);
    let comparison = compared(&before, &map(&[("pivot_limit", 8.0)]), &["a"]);
    assert!(comparison.reasons_not_comparable(End).is_empty() && comparison.lines().len() == 1);
}

#[test]
fn pieces_the_previous_run_lacks_make_runs_not_comparable() {
    let before = run(&[], &["a"]);
    let comparison = compared(&before, &map(&[]), &["a", "b"]);
    assert_eq!(comparison.reasons_not_comparable(End).len(), 1);
}

#[test]
fn pieces_only_the_previous_run_holds_leave_runs_comparable() {
    let before = run(&[], &["a", "b"]);
    let comparison = compared(&before, &map(&[]), &["a"]);
    assert!(comparison.reasons_not_comparable(End).is_empty() && comparison.dropped_pieces == 1);
}

#[test]
fn runs_made_alike_print_no_difference() {
    let before = run(&[("settled_lag", 8.0)], &["a"]);
    assert!(compared(&before, &map(&[("settled_lag", 8.0)]), &["a"]).lines().is_empty());
}

#[test]
fn an_older_run_reads_its_rule_weights_as_switches() {
    let json = serde_json::json!({"label": "before", "timestamp": 0, "seconds": 0.0, "settings": {},
        "weights": {"key.entry": 2.0, "key.propose_all": 0.0}, "sets": [], "pieces": []});
    let before: RunRecord = serde_json::from_value(json).unwrap();
    let expected = BTreeMap::from([("key.entry".to_string(), true), ("key.propose_all".to_string(), false)]);
    assert_eq!(before.switches, expected);
}
