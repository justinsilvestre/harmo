mod one_point;
mod published;

use harmo_bench::report::*;

#[test]
fn set_records_saved_with_the_old_measures_still_load() {
    let json = r#"{"name": "tune", "pieces": 1, "frames": 8, "rates": [0.5], "mean_offered": 2.0,
        "agreement": {"analyst_agreement": [0.5], "consensus_rate": [0.5], "mean_offered": 2.0}}"#;
    let record: SetRecord = serde_json::from_str(json).unwrap();
    assert!(record.agreement.is_some_and(|a| a.practice.is_none()));
}

#[test]
fn set_records_without_key_status_still_load() {
    let json = r#"{"name": "tune", "pieces": 1, "frames": 8, "rates": [0.5], "agreement": null}"#;
    let record: SetRecord = serde_json::from_str(json).unwrap();
    assert_eq!(record.key_status, None);
}
