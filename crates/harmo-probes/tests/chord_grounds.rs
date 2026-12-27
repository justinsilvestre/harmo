//! That each rule for chords and offers decides the same from the notes it reports alone.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::offers::config::OfferConfig;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo_probes::chord_grounds::probe;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn each_reason_for_a_chord_or_an_offer_stands_by_its_notes_alone() {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let mut kinds = BTreeSet::new();
    for fixture in ["cadence", "modulation", "tonicization"] {
        let path = format!("{}/../../tests/fixtures/{fixture}.musicxml", env!("CARGO_MANIFEST_DIR"));
        let slices = slice_score(&read_score(Path::new(&path)).unwrap());
        let checked = probe((fixture, &slices), (&rules, &OfferConfig::default()), 1);
        assert!(checked.failed.is_empty(), "{fixture}: {:#?}", checked.examples);
        kinds.extend(checked.reasons.into_keys());
    }
    assert!(kinds.len() >= 15, "too few kinds of reason met: {kinds:?}");
}
