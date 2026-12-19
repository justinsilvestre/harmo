use harmo::engine::ruleset::Weights;
use harmo_bench::runner::EvalConfig;
use harmo_bench::settings::*;

fn overrides() -> Weights {
    Weights::from([("safety_stop".to_string(), 50.0), ("key.modulation".to_string(), 2.0)])
}

#[test]
fn applying_settings_leaves_only_rule_overrides() {
    let (_, rest) = apply_settings(&EvalConfig::default(), &overrides());
    assert_eq!(rest, Weights::from([("key.modulation".to_string(), 2.0)]));
}

#[test]
fn applying_settings_sets_the_search_setting_named() {
    let (config, _) = apply_settings(&EvalConfig::default(), &overrides());
    assert_eq!(config.offers.engine.safety_stop, 50);
}

#[test]
fn a_judging_setting_is_set_by_name() {
    let mut config = EvalConfig::default();
    set_setting(&mut config, "pivot_limit", 4.0);
    assert_eq!(config.pivot_limit, 4.0);
}

#[test]
fn a_rule_id_is_not_a_setting() {
    assert!(!is_setting("key.modulation"));
}

#[test]
fn a_run_records_every_setting() {
    let recorded = settings_of(&EvalConfig::default());
    assert!(setting_names().all(|name| recorded.contains_key(name)));
}

#[test]
fn a_run_records_an_equivalence_left_out() {
    let mut config = EvalConfig::default();
    config.equivalences = config.equivalences.without(harmo_bench::equivalence::EQUIVALENCES[0]);
    assert_eq!(settings_of(&config).keys().filter(|k| k.starts_with("without_equivalence_")).count(), 1);
}
