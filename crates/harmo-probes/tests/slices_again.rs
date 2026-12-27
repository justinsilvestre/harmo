//! That a slice heard again, and what an explanation keeps of it, give what the search decided.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::Config;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo_probes::slices_again::probe;
use std::path::Path;

#[test]
fn what_is_kept_of_a_slice_gives_every_decision_that_the_search_made_there() {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    for fixture in ["cadence", "modulation", "tonicization"] {
        let path = format!("{}/../../tests/fixtures/{fixture}.musicxml", env!("CARGO_MANIFEST_DIR"));
        let slices = slice_score(&read_score(Path::new(&path)).unwrap());
        let checked = probe((fixture, &slices), (&rules, &Config::default()));
        assert!(checked.differ.is_empty(), "{fixture}: {:?}", checked.differ);
        assert!(checked.dropped > 0 && checked.dropped_differ.is_empty(), "{fixture}");
        assert!(checked.kept_differ.is_empty(), "{fixture}: {:?}", checked.kept_differ);
    }
}
