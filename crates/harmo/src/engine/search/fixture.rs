//! A search of the test scores, for the unit tests that make one step's decisions again.

use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::ruleset::{Overrides, RuleSet};
use crate::engine::search::continuations::{continuations, extend_chord_hypotheses};
use crate::engine::search::decisions::SliceDecisions;
use crate::engine::search::exits::Exits;
use crate::engine::search::listener::rehear::ruled_out;
use crate::engine::search::pending::Pending;
use crate::engine::search::proposals::{Proposals, propose, propose_chords};
use crate::engine::search::step::Search;
use crate::engine::search::timing::Stopwatch;
use crate::engine::search::{Config, analyze};
use crate::score::musicxml::read_score;
use crate::score::slicing::slice_score;

const FIXTURES: [&str; 3] = ["cadence", "modulation", "tonicization"];

/// Runs `f` with the moment of each slice of the test scores and the interpretations held before it.
pub fn at_each_slice(mut f: impl FnMut(&Moment, &[KeyHypothesisId], &RuleSet)) {
    let rules = RuleSet::new(crate::rules::default_rules(), &Overrides::new()).unwrap();
    for name in FIXTURES {
        let path = format!("../../tests/fixtures/{name}.musicxml");
        let slices = slice_score(&read_score(std::path::Path::new(&path)).unwrap());
        let layers = analyze(&slices, &rules, &Config::default()).layers;
        for index in 0..slices.len() {
            let before = index.checked_sub(1).and_then(|before| layers.key.ranking(before));
            let held: Vec<KeyHypothesisId> = before.map(|held| held.iter().collect()).unwrap_or_default();
            f(&Moment { slices: &slices, index, layers: &layers }, &held, &rules);
        }
    }
}

/// The exits of the interpretations held, as the search reads them at the slice.
pub fn exits(moment: &Moment, held: &[KeyHypothesisId], rules: &RuleSet) -> Exits {
    let mut exits = Exits::of(moment, held);
    exits.read_keys_in_play();
    exits.set_rehearing(&ruled_out(&extended(moment, held, rules), moment));
    exits
}

/// The interpretations held, extended by the slice.
pub fn extended(moment: &Moment, held: &[KeyHypothesisId], rules: &RuleSet) -> Pending {
    continuations(moment, held, extend_chord_hypotheses(moment, held, rules))
}

/// The new readings proposed at the slice.
pub fn proposals(moment: &Moment, exits: &Exits, rules: &RuleSet) -> Proposals {
    propose(propose_chords(moment, rules), moment, rules, &exits.held_keys())
}

/// Every interpretation proposed at the slice, before the tests of evidence.
pub fn proposed(moment: &Moment, held: &[KeyHypothesisId], rules: &RuleSet) -> Pending {
    let (config, stopwatch) = (Config::default(), Stopwatch::start());
    Search { rules, config: &config, stopwatch, audit: None }.step(moment, held, &mut None::<SliceDecisions>)
}
