use harmo::offers::config::OfferConfig;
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
    assert_eq!(setting_names().collect::<HashSet<_>>().len(), SETTINGS.len());
}

#[test]
fn the_common_chord_offer_is_on_by_default_and_has_no_setting() {
    assert!(OfferConfig::default().common_chord_before_sign);
    assert!(!set_setting(&mut OfferConfig::default(), "offer.common_chord_before_sign", 0.0));
}

#[test]
fn an_unknown_name_sets_nothing() {
    assert!(!set_setting(&mut OfferConfig::default(), "offer.no_such_rule", 0.0));
}
