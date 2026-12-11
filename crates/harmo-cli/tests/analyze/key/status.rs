use harmo::engine::model::Category;
use harmo::engine::trace::difference::RuleDifference;
use harmo::offers::key_status::KeyRivalry;
use harmo::output::analysis::ReadingOutput;
use harmo::output::key::status::KeyStatusOutput;
use harmo::output::key::status::RivalKeyOutput;
use harmo_cli::analyze::key::status::*;

fn reading(key: &str, figure: &str) -> ReadingOutput {
    ReadingOutput {
        key: key.into(),
        figure: figure.into(),
        chord: "C".into(),
        degree: "V".into(),
        secondary: None,
        quality: "",
        inversion: 0,
        root: "C".into(),
        category: Category::Diatonic,
    }
}

fn difference(rule: &'static str, amount: f32) -> RuleDifference {
    RuleDifference { rule, amount }
}

fn status(open: bool, evidence: Vec<RuleDifference>) -> KeyStatusOutput {
    let rival = RivalKeyOutput {
        key: "C".into(),
        reading: reading("C", "V7"),
        score_gap: 0.04,
        rivalry: KeyRivalry::Scope,
        parted: Some(39.0),
        parted_measure: Some("14".into()),
        evidence,
    };
    KeyStatusOutput {
        open,
        leading_key: "G".into(),
        leading_reading: reading("G", "V7/IV"),
        rival: Some(rival),
    }
}

#[test]
fn an_open_key_names_the_rivalry_both_readings_and_the_rules_for_each_key() {
    let evidence = vec![difference("key.modulation", 1.0), difference("key.segment_profile", -0.314)];
    assert_eq!(
        key_status_line(&status(true, evidence), "G").unwrap(),
        "key open, tonicization or modulation: V7/IV in G, or V7 in C (0.0 apart since m14); \
         for G: key.modulation 1.00; for C: key.segment_profile 0.31"
    );
}

#[test]
fn the_key_of_the_span_reading_comes_first() {
    let evidence = vec![difference("key.modulation", 1.0), difference("key.segment_profile", -0.314)];
    assert_eq!(
        key_status_line(&status(true, evidence), "C").unwrap(),
        "key open, tonicization or modulation: V7 in C, or V7/IV in G (0.0 apart since m14); \
         for C: key.segment_profile 0.31; for G: key.modulation 1.00"
    );
}

#[test]
fn a_settled_key_has_no_line() {
    assert!(key_status_line(&status(false, vec![]), "G").is_none());
}

#[test]
fn an_open_key_without_a_rival_has_no_line() {
    let status = KeyStatusOutput { rival: None, ..status(true, vec![]) };
    assert!(key_status_line(&status, "G").is_none());
}

#[test]
fn each_key_names_at_most_three_rules() {
    let evidence = (0..5).map(|n| difference("key.modulation", 1.0 - n as f32 / 10.0)).collect();
    assert_eq!(key_status_line(&status(true, evidence), "G").unwrap().matches("key.modulation").count(), 3);
}

#[test]
fn a_key_with_no_rule_in_its_favour_is_left_out() {
    let evidence = vec![difference("key.modulation", 1.0)];
    assert!(!key_status_line(&status(true, evidence), "G").unwrap().contains("for C"));
}
