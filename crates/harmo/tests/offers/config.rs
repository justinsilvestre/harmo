use harmo::offers::config::OfferConfig;
use harmo::offers::offer::OFFER_RULES;

#[test]
fn leaving_out_the_pivot_rules_switches_off_three_offer_rules() {
    let config = OfferConfig::default().without_pivot_rules();
    assert_eq!((0..OFFER_RULES.len()).filter(|&index| !config.offers_by(index)).count(), 3);
}

#[test]
fn switching_an_offer_rule_back_on_restores_it() {
    let mut config = OfferConfig::default();
    config.switch_offer_rule(3, false);
    config.switch_offer_rule(3, true);
    assert!(config.offers_by(3));
}
