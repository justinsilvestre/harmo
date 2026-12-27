//! That what is told of how keys came into play is what the search decided, and is in the notes.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::offers::config::OfferConfig;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo_probes::key_accounts::probe;
use std::path::Path;

#[test]
fn each_event_told_of_a_key_is_given_by_the_search_s_own_steps_and_stands_by_its_notes_alone() {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    for fixture in ["cadence", "modulation", "tonicization"] {
        let path = format!("{}/../../tests/fixtures/{fixture}.musicxml", env!("CARGO_MANIFEST_DIR"));
        let slices = slice_score(&read_score(Path::new(&path)).unwrap());
        let checked = probe((fixture, &slices), (&rules, &OfferConfig::default()), 1);
        assert_eq!(checked.differ, 0, "{fixture}");
        assert!(checked.untrue.is_empty(), "{fixture}: {:#?}", checked.untrue);
        assert!(checked.events > 0, "{fixture}");
    }
}
