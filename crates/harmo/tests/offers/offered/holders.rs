use harmo::offers::offer::OFFER_RULES;
use harmo::offers::offered::holders::FURTHER_BEFORE;

#[test]
fn the_readings_offered_further_from_the_best_go_before_an_offer_rule_that_exists() {
    assert!(OFFER_RULES.iter().any(|rule| rule.id == FURTHER_BEFORE));
}
