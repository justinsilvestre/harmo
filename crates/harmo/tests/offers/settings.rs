use harmo::offers::config::OfferConfig;
use harmo::offers::offer::OFFER_RULES;
use harmo::offers::settings::{SETTINGS, set_setting, setting_names, settings_of};
use std::collections::HashSet;

/// Returns the value a setting reads back after being set to `value` on the default configuration.
fn read_back(name: &str, value: f64) -> Option<f64> {
    let mut config = OfferConfig::default();
    set_setting(&mut config, name, value);
    settings_of(&config).find(|(setting, _)| *setting == name).map(|(_, value)| value)
}

#[test]
fn every_setting_reads_back_the_value_it_was_set_to() {
    let differing: Vec<&str> = setting_names().filter(|name| read_back(name, 1.0) != Some(1.0)).collect();
    assert_eq!(differing, Vec::<&str>::new());
}

#[test]
fn no_two_settings_share_a_name() {
    assert_eq!(setting_names().collect::<HashSet<_>>().len(), SETTINGS.len() + OFFER_RULES.len());
}

#[test]
fn a_negative_value_leaves_an_optional_setting_unset() {
    let mut config = OfferConfig::default();
    set_setting(&mut config, "merged_kin", -1.0);
    assert_eq!(config.engine.merged_kin, None);
}

#[test]
fn setting_a_margin_changes_the_field_it_names() {
    let mut config = OfferConfig::default();
    set_setting(&mut config, "offer_margin", 0.5);
    assert_eq!(config.offer_margin, 0.5);
}

#[test]
fn an_offer_rule_is_switched_off_by_its_id() {
    let mut config = OfferConfig::default();
    set_setting(&mut config, "offer.tonic_arrival", 0.0);
    let index = OFFER_RULES.iter().position(|rule| rule.id == "offer.tonic_arrival").unwrap();
    assert!(!config.offers_by(index));
}

#[test]
fn every_offer_rule_is_on_by_default() {
    let config = OfferConfig::default();
    assert!((0..OFFER_RULES.len()).all(|index| config.offers_by(index)));
}

#[test]
fn an_unknown_name_sets_nothing() {
    assert!(!set_setting(&mut OfferConfig::default(), "offer.no_such_rule", 0.0));
}
