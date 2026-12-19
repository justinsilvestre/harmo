//! The record of what the search did with everything it proposed, checked on short constructed progressions.

mod properties;

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::audit::{Outcome, SliceAudit};
use harmo::engine::search::{Config, analyze};
use harmo::engine::test_layers::{i_v_i, slice_of};
use harmo::score::slicing::Slice;

/// The default settings, with the record on and the safety stop off.
fn config() -> Config {
    Config { safety_stop: 0, record_holding: true, ..Config::default() }
}

/// I–IV–V–I in C major, then V7 of G and G: a change of key, one chord per quarter note.
fn to_the_dominant() -> Vec<Slice> {
    let chords: [&[(&str, i32)]; 6] = [
        &[("C", 48), ("E", 64), ("G", 67)],
        &[("F", 41), ("A", 65), ("C", 72)],
        &[("G", 43), ("B", 62), ("D", 67)],
        &[("C", 48), ("E", 64), ("G", 67)],
        &[("D", 50), ("F#", 66), ("A", 69), ("C", 72)],
        &[("G", 43), ("B", 62), ("D", 67)],
    ];
    chords.iter().enumerate().map(|(at, notes)| slice_of(at as f64, notes)).collect()
}

fn holding(slices: &[Slice]) -> Vec<SliceAudit> {
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).unwrap();
    analyze(slices, &rules, &config()).holding
}

fn count(holding: &[SliceAudit], outcome: Outcome) -> usize {
    holding.iter().filter_map(|audit| audit.outcomes.get(&outcome)).sum()
}

#[test]
fn the_record_counts_the_parents_that_the_search_chose() {
    let holding = [holding(&i_v_i()), holding(&to_the_dominant())].concat();
    assert_eq!(count(&holding, Outcome::RecordDisagrees), 0);
}

#[test]
fn the_record_covers_every_slice() {
    assert_eq!(holding(&to_the_dominant()).len(), 6);
}
