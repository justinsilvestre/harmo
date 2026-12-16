//! The design of the search that holds a listener state (`--listener-state 1`, docs/design/listener-state.md),
//! checked on short constructed progressions through the record of what it held. The same checks on real pieces
//! are in harmo-bench's `listener_properties`.

use harmo::engine::rule::Hook;
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::audit::properties::{
    dropped_without_contradiction, implied_chords_apart, local_tonic_answers_missing,
    local_tonics_without_event, opening_keys_missing, pasts_not_kept, pasts_shared, readings_without_event,
    scores_computed, states_differ, states_held_twice,
};
use harmo::engine::search::listener::order::Order;
use harmo::engine::search::{Analysis, Config, analyze};
use harmo::engine::test_layers::{i_v_i, slice_of};
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::{offered_at, offered_sourced};
use harmo::offers::settings::set_setting;
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;
use std::collections::BTreeSet;

/// The settings of `--listener-state 1`, with the record on and the safety stop as it is.
fn config() -> Config {
    let mut config = OfferConfig::default();
    set_setting(&mut config, "listener_state", 1.0);
    Config { record_holding: true, ..config.engine }
}

fn rules(weights: &Weights) -> RuleSet {
    RuleSet::new(harmo::rules::default_rules(), weights).unwrap()
}

fn progression(chords: &[&[(&str, i32)]]) -> Vec<Slice> {
    chords.iter().enumerate().map(|(at, notes)| slice_of(at as f64, notes)).collect()
}

const C: &[(&str, i32)] = &[("C", 48), ("E", 64), ("G", 67)];
const F: &[(&str, i32)] = &[("F", 41), ("A", 65), ("C", 72)];
const G: &[(&str, i32)] = &[("G", 43), ("B", 62), ("D", 67)];
const D7: &[(&str, i32)] = &[("D", 50), ("F#", 66), ("A", 69), ("C", 72)];
const A_MINOR: &[(&str, i32)] = &[("A", 45), ("C", 64), ("E", 69)];

/// The progressions checked: I–V–I in C; I–IV–V–I then V7 of G and G; a tonicization of G that goes back to C
/// (I–V7/V–V–IV–I); and a modulation to G confirmed by a second cadence there (… V7–I in G, IV–V7–I in G).
fn progressions() -> Vec<(&'static str, Vec<Slice>)> {
    vec![
        ("I-V-I", i_v_i()),
        ("to the dominant", progression(&[C, F, G, C, D7, G])),
        ("a tonicization of G", progression(&[C, D7, G, F, C])),
        ("a modulation to G", progression(&[C, A_MINOR, D7, G, C, D7, G])),
    ]
}

/// A progression's name, the search's analysis of it, and its slices.
type Run = (&'static str, Analysis, Vec<Slice>);

fn analyses(weights: &Weights) -> Vec<Run> {
    analyses_in(weights, Order::Proposed)
}

/// Runs the search on each progression, taking the histories at each slice in the order given
/// (`search::listener::order`).
fn analyses_in(weights: &Weights, order: Order) -> Vec<Run> {
    let (rules, config) = (rules(weights), Config { listener_order: order, ..config() });
    progressions()
        .into_iter()
        .map(|(name, slices)| (name, analyze(&slices, &rules, &config), slices))
        .collect()
}

/// Runs a check on each progression and lists what it finds, each line naming the progression.
fn found(check: impl Fn(&Analysis, &[Slice]) -> Vec<String>) -> Vec<String> {
    let lines = |(name, analysis, slices): Run| {
        check(&analysis, &slices).into_iter().map(move |line| format!("{name}: {line}"))
    };
    analyses(&Weights::new()).into_iter().flat_map(lines).collect()
}

#[test]
fn readings_enter_only_by_events() {
    let found = found(|analysis, slices| {
        let local = local_tonics_without_event(&analysis.holding, slices);
        [readings_without_event(analysis, slices), local].concat()
    });
    assert!(found.is_empty(), "readings entered with no event:\n{}", found.join("\n"));
}

#[test]
fn no_two_hypotheses_held_leave_the_same_state() {
    let found = found(|analysis, _| states_held_twice(&analysis.holding));
    assert!(found.is_empty(), "states held twice:\n{}", found.join("\n"));
}

#[test]
fn every_history_merged_is_kept_as_a_past() {
    let found = found(|analysis, _| pasts_not_kept(&analysis.holding, &analysis.layers));
    assert!(found.is_empty(), "pasts lost:\n{}", found.join("\n"));
}

#[test]
fn a_merged_hypothesis_never_shares_its_past_with_the_one_held() {
    let found = found(|analysis, _| pasts_shared(&analysis.holding));
    assert!(found.is_empty(), "pasts shared:\n{}", found.join("\n"));
}

#[test]
fn the_chords_a_line_implies_are_answers_of_one_state() {
    let found = found(|analysis, slices| implied_chords_apart(&analysis.holding, slices));
    assert!(found.is_empty(), "implied chords held apart:\n{}", found.join("\n"));
}

#[test]
fn both_answers_to_a_local_tonic_are_carried_by_one_state() {
    let found = found(|analysis, _| local_tonic_answers_missing(&analysis.holding));
    assert!(found.is_empty(), "local tonics carried one way:\n{}", found.join("\n"));
}

/// Returns the readings offered by the listener states for slice `now` of a progression, heard through its end,
/// each as its key and figure with the step that offered it.
fn offered_by_states(slices: &[Slice], now: usize) -> Vec<(String, &'static str)> {
    let mut offers = OfferConfig::default();
    set_setting(&mut offers, "listener_state", 1.0);
    set_setting(&mut offers, "offer_by_states", 1.0);
    let analysis = analyze(slices, &rules(&Weights::new()), &offers.engine);

    let heard = Heard::through(&analysis, slices, now, slices.len() - 1);
    let pool = OfferPool::for_offers(&heard, &offers).expect("a beam is held");
    let offered = offered_sourced(&heard, &pool, &offers);
    offered
        .into_iter()
        .map(|(_, label, source)| (format!("{}: {}", label.key.name(), label.figure()), source))
        .collect()
}

#[test]
fn both_answers_to_a_local_tonic_are_offered_from_their_own_holders() {
    let offered = offered_by_states(&progression(&[C, F, G, C, D7, G]), 4);
    let held =
        |name: &str| offered.iter().any(|(label, source)| label == name && ["held", "past"].contains(source));
    assert!(held("C: V7/V") && held("G: V7"), "offered: {offered:?}");
}

#[test]
fn the_opening_reading_is_held_in_every_key_whose_scale_holds_the_notes() {
    let found = found(|analysis, slices| opening_keys_missing(&analysis.holding, slices));
    assert!(found.is_empty(), "opening keys missing:\n{}", found.join("\n"));
}

#[test]
fn nothing_is_dropped_but_by_a_contradiction_a_sharpening_or_a_merge() {
    let found = found(|analysis, _| dropped_without_contradiction(analysis));
    assert!(found.is_empty(), "dropped otherwise:\n{}", found.join("\n"));
}

#[test]
fn no_score_is_computed() {
    let found = found(|analysis, _| scores_computed(analysis));
    assert!(found.is_empty(), "scores computed:\n{}", found.join("\n"));
}

/// Runs the search and the offers by states at every slice of each progression with scores forbidden throughout, so
/// that any function computing or comparing a score or a fit fails (`harmo::engine::unscored`), and compares what
/// is held and offered with the run as it is made otherwise.
#[test]
fn nothing_held_or_offered_needs_a_score() {
    let base = analyses(&Weights::new());
    let mut found = Vec::new();
    for (name, slices) in progressions() {
        let run = std::panic::catch_unwind(|| {
            let _forbidden = harmo::engine::unscored::forbid(true);
            let analysis = analyze(&slices, &rules(&Weights::new()), &config());
            let offered = offered_sets(&analysis, &slices);
            (analysis, offered)
        });
        let Ok((analysis, offered)) = run else {
            found.push(format!("{name}: a score is computed"));
            continue;
        };
        let (_, before, _) = base.iter().find(|(n, ..)| *n == name).expect("the progression was run");
        found.extend(states_differ(&before.holding, &analysis.holding).map(|d| format!("{name}: {d}")));
        if offered_sets(before, &slices) != offered {
            found.push(format!("{name}: the readings offered differ"));
        }
    }
    assert!(found.is_empty(), "scores forbidden:\n{}", found.join("\n"));
}

/// Sets every rule whose hooks only score to zero at once, and doubles every weight. A rule with another hook
/// (one that proposes, admits, hears a bass or names a rival) keeps its weight where scores are zeroed: its weight
/// switches that hook on or off rather than changing a score.
#[test]
fn rule_weights_change_nothing_held_or_offered() {
    let base = analyses(&Weights::new());
    let rules = harmo::rules::default_rules();
    let zeroed: Weights = (rules.iter().filter(|r| r.hooks.iter().all(Hook::only_scores)))
        .map(|r| (r.id.to_string(), 0.0))
        .collect();
    let doubled: Weights = rules.iter().map(|r| (r.id.to_string(), r.default_weight * 2.0)).collect();
    let mut found = Vec::new();
    for (change, weights) in [("every score set to zero", zeroed), ("every weight doubled", doubled)] {
        found.extend(differences(&base, &analyses(&weights), change));
    }
    assert!(found.is_empty(), "rule weights change what is held or offered:\n{}", found.join("\n"));
}

#[test]
fn the_order_of_histories_changes_nothing_held_or_offered() {
    let base = analyses(&Weights::new());
    let mut found = Vec::new();
    for (change, order) in [("reversed", Order::Reversed), ("shuffled", Order::Shuffled(7919))] {
        found.extend(differences(&base, &analyses_in(&Weights::new(), order), change));
    }
    assert!(
        found.is_empty(),
        "the order of histories changes what is held or offered:\n{}",
        found.join("\n")
    );
}

fn differences(base: &[Run], changed: &[Run], change: &str) -> Vec<String> {
    let differ = |((name, a, slices), (_, b, _)): (&Run, &Run)| {
        let held = states_differ(&a.holding, &b.holding);
        let offered = (offered_sets(a, slices) != offered_sets(b, slices))
            .then(|| "the readings offered differ".into());
        held.or(offered).map(|d| format!("{name}, {change}: {d}"))
    };
    base.iter().zip(changed).filter_map(differ).collect()
}

/// The readings offered by the listener states at each slice of a progression, as sets.
fn offered_sets(analysis: &Analysis, slices: &[Slice]) -> Vec<BTreeSet<String>> {
    let mut offers = OfferConfig::default();
    set_setting(&mut offers, "listener_state", 1.0);
    set_setting(&mut offers, "offer_by_states", 1.0);
    let label = |label: Label| format!("{}: {}", label.key.name(), label.figure());
    (0..slices.len())
        .map(|at| offered_at(analysis, slices, at, &offers).into_iter().map(label).collect())
        .collect()
}
