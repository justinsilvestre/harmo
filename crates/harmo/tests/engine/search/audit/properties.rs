//! The design of the search that holds a listener state (`--listener-state 1`, docs/design/listener-state.md),
//! checked on short constructed progressions through the record of what it held. The same checks on real pieces
//! are in harmo-bench's `listener_properties`.

use harmo::engine::rule::Hook;
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::audit::properties::{
    dropped_without_contradiction, local_tonics_held_one_way, local_tonics_without_event,
    opening_keys_missing, pasts_not_kept, pasts_shared, readings_without_event, states_differ,
    states_held_twice,
};
use harmo::engine::search::{Analysis, Config, analyze};
use harmo::engine::test_layers::{i_v_i, slice_of};
use harmo::offers::config::OfferConfig;
use harmo::offers::settings::set_setting;
use harmo::score::slicing::Slice;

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
    let (rules, config) = (rules(weights), config());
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
#[ignore = "fails (property 1): the test by figure lets a chord enter where one of its members sounds altered, taken as a nonchord tone (G minor over G-B-D); and a chord read as applied brings its goal into play though all its notes belong to the key it is read in, counting both forms of a minor key's sixth and seventh degrees"]
fn readings_enter_only_by_events() {
    let found = found(|analysis, slices| {
        let local = local_tonics_without_event(&analysis.holding);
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
fn every_history_merged_is_kept_as_a_past_with_its_deficit() {
    let found = found(|analysis, _| pasts_not_kept(&analysis.holding, &analysis.layers));
    assert!(found.is_empty(), "pasts lost:\n{}", found.join("\n"));
}

#[test]
fn a_merged_hypothesis_never_shares_its_past_with_the_one_held() {
    let found = found(|analysis, _| pasts_shared(&analysis.holding));
    assert!(found.is_empty(), "pasts shared:\n{}", found.join("\n"));
}

#[test]
#[ignore = "fails (property 3): an applied chord names its goal in the mode its function gives (V7/V in F: C major) while the modulating history holds the other mode (c minor), so the keys in play differ and the two answers are two readings; other cases follow from the failures of property 1"]
fn a_local_tonic_is_held_both_modulated_to_and_tonicized_as_one_reading() {
    let found = found(|analysis, _| local_tonics_held_one_way(&analysis.holding));
    assert!(found.is_empty(), "local tonics held one way:\n{}", found.join("\n"));
}

#[test]
fn the_opening_reading_is_held_in_every_key_whose_scale_holds_the_notes() {
    let found = found(|analysis, slices| opening_keys_missing(&analysis.holding, slices));
    assert!(found.is_empty(), "opening keys missing:\n{}", found.join("\n"));
}

#[test]
#[ignore = "fails (property 4): the listener state leaves out the key before an area not yet borne out, but the sign test still reads it (`rules::key::sign::returns_to_key_before` in `Exits::has_sign`), so histories merged as one later admit different readings"]
fn nothing_is_dropped_but_by_a_contradiction_a_sharpening_or_a_merge() {
    let found = found(|analysis, _| dropped_without_contradiction(analysis));
    assert!(found.is_empty(), "dropped otherwise:\n{}", found.join("\n"));
}

#[test]
fn scaling_every_weight_changes_no_state_held() {
    let base = analyses(&Weights::new());
    let defaults = harmo::rules::default_rules();
    let mut found = Vec::new();
    for factor in [2.0, 0.5] {
        let weights: Weights =
            defaults.iter().map(|r| (r.id.to_string(), r.default_weight * factor)).collect();
        found.extend(differences(&base, &analyses(&weights), &format!("every weight times {factor}")));
    }
    assert!(found.is_empty(), "scaled weights change what is held:\n{}", found.join("\n"));
}

/// Sets to zero, in turn, each rule whose hooks only score. A rule with another hook (one that proposes,
/// admits, hears a bass or names a rival) is left out: its weight switches that hook on or off rather than
/// changing a score.
#[test]
#[ignore = "fails after f202c1af: chord.completeness at zero changes one state of a tonicization of G (D minor over F, in g); a test reads what the state leaves out"]
fn setting_any_one_rule_to_zero_changes_no_state_held() {
    let base = analyses(&Weights::new());
    let mut found = Vec::new();
    let rules = harmo::rules::default_rules();
    for rule in rules.iter().filter(|r| r.default_weight != 0.0 && only_scores(r.hooks)) {
        let weights: Weights = [(rule.id.to_string(), 0.0)].into_iter().collect();
        found.extend(differences(&base, &analyses(&weights), &format!("{} set to zero", rule.id)));
    }
    assert!(found.is_empty(), "a rule set to zero changes what is held:\n{}", found.join("\n"));
}

/// Reports whether a rule has hooks and all of them only score.
pub fn only_scores(hooks: &[Hook]) -> bool {
    let scores = |hook: &Hook| {
        let kind = hook.kind();
        ["_slice", "_transition", "_departure", "_close"].iter().any(|end| kind.ends_with(end))
    };
    !hooks.is_empty() && hooks.iter().all(scores)
}

fn differences(base: &[Run], changed: &[Run], change: &str) -> Vec<String> {
    let differ = |((name, a, _), (_, b, _)): (&Run, &Run)| {
        states_differ(&a.holding, &b.holding).map(|d| format!("{name}, {change}: {d}"))
    };
    base.iter().zip(changed).filter_map(differ).collect()
}
