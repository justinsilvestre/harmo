//! The design of the search that holds hypotheses by evidence, checked on short constructed progressions through the
//! record of what it did with everything it proposed. The same checks on real pieces are in harmo-bench's
//! `evidence_properties`.

mod properties;

use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::audit::{Outcome, SliceAudit};
use harmo::engine::search::{Config, analyze};
use harmo::engine::test_layers::{i_v_i, slice_of};
use harmo::score::slicing::Slice;

/// The settings of the round's combined build, with the record on and the safety stop off.
fn config() -> Config {
    Config {
        hold_by_evidence: true,
        contradiction_test: 3,
        chord_entry: true,
        key_entry_sign: true,
        cloud_keys: true,
        cloud_chords: true,
        cloud_members_held: false,
        safety_stop: 0,
        record_holding: true,
        ..Config::default()
    }
}

/// The rules of the combined build, with every weight multiplied by `factor`.
fn rules(factor: f32) -> RuleSet {
    let defaults = harmo::rules::default_rules();
    let mut weights: Weights =
        defaults.iter().map(|r| (r.id.to_string(), r.default_weight * factor)).collect();
    weights.insert("key.held_departure.at_next_chord".into(), 1.0);
    weights.insert("key.area_duration.within_phrase".into(), 1.0);
    RuleSet::new(defaults, &weights).unwrap()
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

fn holding(slices: &[Slice], factor: f32) -> Vec<SliceAudit> {
    analyze(slices, &rules(factor), &config()).holding
}

fn count(holding: &[SliceAudit], outcome: Outcome) -> usize {
    holding.iter().filter_map(|audit| audit.outcomes.get(&outcome)).sum()
}

#[test]
fn the_record_counts_the_parents_that_the_search_chose() {
    let holding = [holding(&i_v_i(), 1.0), holding(&to_the_dominant(), 1.0)].concat();
    assert_eq!(count(&holding, Outcome::RecordDisagrees), 0);
}

#[test]
fn the_record_covers_every_slice() {
    assert_eq!(holding(&to_the_dominant(), 1.0).len(), 6);
}

#[test]
fn on_i_v_i_each_hearing_is_held_once() {
    let held_twice: usize = holding(&i_v_i(), 1.0).iter().map(SliceAudit::held_twice).sum();
    assert_eq!(held_twice, 0);
}

#[test]
#[ignore = "fails (nothing dropped but by a named test): unsettled groups bar every member but the best-scoring \
            from opening new segments, and with `cloud_members_held` off leave those members out"]
fn on_i_v_i_nothing_is_dropped_but_by_a_named_test() {
    let holding = holding(&i_v_i(), 1.0);
    let broken: usize = holding
        .iter()
        .flat_map(|audit| &audit.outcomes)
        .filter(|(outcome, _)| outcome.breaks_design())
        .map(|(_, count)| count)
        .sum();
    assert_eq!(broken, 0);
}

#[test]
fn on_i_v_i_doubling_every_weight_changes_no_hearing_held() {
    let hearings = |factor| holding(&i_v_i(), factor).into_iter().map(|a| a.hearings).collect::<Vec<_>>();
    assert_eq!(hearings(2.0), hearings(1.0));
}
