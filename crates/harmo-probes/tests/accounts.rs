//! That every moment of a piece is explained, and that no account fails.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::offers::config::OfferConfig;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo_probes::accounts::probe;
use std::path::Path;

#[test]
fn every_moment_is_explained_with_the_readings_refused_too() {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let path = format!("{}/../../tests/fixtures/modulation.musicxml", env!("CARGO_MANIFEST_DIR"));
    let slices = slice_score(&read_score(Path::new(&path)).unwrap());
    let explained =
        |refused| probe(("modulation", &slices), (&rules, &OfferConfig::default()), (refused, f64::INFINITY));
    let (offered, all) = (explained(false), explained(true));
    assert_eq!((offered.moments, offered.failed), (slices.len(), 0));
    assert_eq!((all.moments, all.failed), (slices.len(), 0));
    assert!(all.readings > offered.readings);
}
