use harmo::engine::key::hooks::{Admitted, KeyAdmitContext, KeyHook, NotAdmitted};
use harmo::engine::model::{Function, Reading};
use harmo::engine::rule::{Hook, Rule};
use harmo::engine::rule::{Param, Topic};
use harmo::engine::ruleset::*;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

const LEVEL: Param = Param { index: 0, name: "level", default: 1.0, unit: "", provenance: "" };

/// Admits a reading where the rule's parameter is above 1.5.
fn admits_above_level(context: &KeyAdmitContext, params: &[f64]) -> Result<Admitted, NotAdmitted> {
    match LEVEL.read(params) > 1.5 {
        true => Ok(Admitted::KeyHeld),
        false => Err(NotAdmitted::of(context.next).expect("F♯ lies outside C major")),
    }
}

fn rule_set_with(overrides: &[(&str, f32)]) -> Result<RuleSet, String> {
    let rule = Rule {
        id: "test.admission",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Key,
        summary: "",
        citations: &[],
        principles: &[],
        explainers: &[],
        params: &[LEVEL],
        hooks: &[Hook::Key(KeyHook::Admit(admits_above_level))],
    };
    RuleSet::new(vec![rule], &overrides.iter().map(|(k, v)| (k.to_string(), *v)).collect())
}

fn admits(rules: &RuleSet) -> bool {
    let [c, d] = ["C", "D"].map(|name| tpc_from_name(name).unwrap());
    let chord = Chord::new(d, Quality::Major);
    let reading = Reading { chord, function: Function::diatonic(Key::new(c, Mode::Major)) };
    rules.key.admits(None, &reading).is_ok()
}

#[test]
fn a_hook_reads_its_rules_default_parameters() {
    assert!(!admits(&rule_set_with(&[]).unwrap()));
}

#[test]
fn a_parameter_is_overridden_by_rule_id_and_name() {
    assert!(admits(&rule_set_with(&[("test.admission.level", 2.0)]).unwrap()));
}

#[test]
fn a_rule_switched_off_has_no_hooks() {
    assert!(admits(&rule_set_with(&[("test.admission", 0.0)]).unwrap()));
}

#[test]
fn an_unknown_parameter_is_an_error() {
    assert!(rule_set_with(&[("test.admission.levels", 2.0)]).is_err());
}

#[test]
fn overridden_parameters_are_listed() {
    let rules = rule_set_with(&[("test.admission.level", 2.0)]).unwrap();
    assert_eq!(rules.overridden_params(), vec![("test.admission.level".to_string(), 2.0)]);
}
