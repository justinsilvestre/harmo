use harmo::engine::model::Category;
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

fn status(open: bool) -> KeyStatusOutput {
    let rival = RivalKeyOutput {
        key: "C".into(),
        reading: reading("C", "V7"),
        score_gap: 0.04,
        rivalry: KeyRivalry::Scope,
        parted: Some(39.0),
        parted_measure: Some("14".into()),
        evidence: vec![],
    };
    KeyStatusOutput {
        open,
        leading_key: "G".into(),
        leading_reading: reading("G", "V7/IV"),
        rival: Some(rival),
    }
}

#[test]
fn an_open_key_names_the_rivalry_and_both_readings() {
    assert_eq!(
        key_status_line(&status(true), "G").unwrap(),
        "key open, tonicization or modulation: V7/IV in G, or V7 in C (since m14)"
    );
}

#[test]
fn the_key_of_the_span_reading_comes_first() {
    assert_eq!(
        key_status_line(&status(true), "C").unwrap(),
        "key open, tonicization or modulation: V7 in C, or V7/IV in G (since m14)"
    );
}

#[test]
fn a_settled_key_has_no_line() {
    assert!(key_status_line(&status(false), "G").is_none());
}

#[test]
fn an_open_key_without_a_rival_has_no_line() {
    let status = KeyStatusOutput { rival: None, ..status(true) };
    assert!(key_status_line(&status, "G").is_none());
}
