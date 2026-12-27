//! A check of the reasons given for chords, readings and offers on whole pieces: each rule, given only the notes that it
//! reported, must decide the same. A reason that something is missing is checked the other way: once the missing note is
//! added, the rule must no longer give it.

mod offers;
mod only;
mod search;

use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::score::slicing::Slice;
use serde::Serialize;
use std::collections::BTreeMap;

/// What the check found in one piece.
#[derive(Debug, Default, Serialize)]
pub struct Checked {
    pub piece: String,
    pub slices: usize,
    /// How many reasons of each kind were checked, each once for the chord or key it was given for.
    pub reasons: BTreeMap<&'static str, usize>,
    /// How many of each kind failed.
    pub failed: BTreeMap<&'static str, usize>,
    /// The first of those that failed, each described.
    pub examples: Vec<String>,
}

/// The most failures described for each kind.
const EXAMPLES: usize = 3;

impl Checked {
    /// Counts a reason of a kind given at a slice, and whether it stands.
    fn count(&mut self, kind: &'static str, stands: bool, describe: impl FnOnce() -> String) {
        *self.reasons.entry(kind).or_default() += 1;
        if stands {
            return;
        }
        let failed = self.failed.entry(kind).or_default();
        *failed += 1;
        if *failed <= EXAMPLES {
            self.examples.push(format!("{kind}: {}", describe()));
        }
    }
}

/// Checks a piece, given by its name and slices: every reason that the search gives for the slices `apart` slices from one
/// another, and those of the offers made for them.
pub fn probe(
    (id, slices): (&str, &[Slice]),
    (rules, config): (&RuleSet, &OfferConfig),
    apart: usize,
) -> Checked {
    let analysis = analyze(slices, rules, &config.engine);
    let mut checked = Checked { piece: id.to_string(), slices: slices.len(), ..Checked::default() };
    let mut only = only::Only::of(slices);
    for index in (0..slices.len()).step_by(apart) {
        search::check((&analysis.layers, &mut only), index, (rules, &config.engine), &mut checked);
        offers::check((&analysis, &mut only), index, config, &mut checked);
    }
    checked
}
