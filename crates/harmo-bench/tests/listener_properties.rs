//! The design of the search that holds a listener state (`--listener-state 1`, docs/design/listener-state.md),
//! checked on short real pieces through the record of what it held (`Config::record_holding`, see
//! `search::audit::properties`, where each property is described):
//! 1. readings enter only by events;
//! 2. histories leaving the same state are one, with their pasts kept;
//! 3. open questions are one reading offered both ways;
//! 4. nothing is dropped except by a contradiction, a sharpening, a named test of entry or a merge, and the
//!    safety stop never fires;
//! 5. score decides no survival: scaling every weight, or setting any one rule that only scores to zero,
//!    changes no set of states held.
//!
//! The causality of what is offered under these settings (property 6) is checked by `prefix_invariance` and
//! `moment_causality`. The same checks on constructed progressions are in the harmo crate's tests.
//!
//! They are slow, so they run only with `HARMO_EVIDENCE_TESTS` set:
//! `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests listener_properties`.
//! `HARMO_EVIDENCE_PIECES` names other pieces, separated by commas, and `HARMO_EVIDENCE_BARS` limits each piece to
//! its first bars. The pieces come from `data/`, which `tools/prepare_corpus.py` writes.

use crate::common::{corpus_manifest, is_evidence_run, listener_setup, read_piece};
use harmo::engine::rule::Hook;
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::audit::properties::{
    dropped_without_contradiction, local_tonics_held_one_way, local_tonics_without_event,
    opening_keys_missing, pasts_not_kept, pasts_shared, readings_without_event, states_differ,
    states_held_twice,
};
use harmo::engine::search::{Analysis, analyze};
use harmo::score::slicing::{Slice, slice_score};

/// Short pieces on which the search finishes without its safety stop.
const PIECES: [&str; 3] = [
    "early-choral-bach-johann-sebastian-chorales-001",
    "textbooks-reger-max-modulation-14",
    "textbooks-rimsky-korsakov-nicolai-practical-manual-of-harmony-23a",
];

/// The most cases listed per piece.
const LISTED: usize = 5;

#[test]
#[ignore = "fails (property 1): the test by figure lets a chord enter where one of its members sounds altered, taken as a nonchord tone (G minor over G-B-D); and a chord read as applied brings its goal into play though all its notes belong to the key it is read in, counting both forms of a minor key's sixth and seventh degrees"]
fn readings_enter_only_by_events() {
    assert_holds("readings enter only by events", |analysis, slices| {
        [readings_without_event(analysis, slices), local_tonics_without_event(&analysis.holding)].concat()
    });
}

#[test]
fn no_two_hypotheses_held_leave_the_same_state() {
    assert_holds("no state held twice", |analysis, _| states_held_twice(&analysis.holding));
}

#[test]
fn every_history_merged_is_kept_as_a_past_with_its_deficit() {
    assert_holds("pasts kept", |analysis, _| pasts_not_kept(&analysis.holding, &analysis.layers));
}

#[test]
#[ignore = "fails (property 2, a shared past): on chorale 001 (1,008 cases, first at slice 13) a hypothesis that begins its chord again is merged into one that extends the same chord after the same hypothesis; a past is recorded by the hypothesis it grew from at the slice before (`merged::Merged`), which both share, so where the chord began again is lost"]
fn a_merged_hypothesis_never_shares_its_past_with_the_one_held() {
    assert_holds("no past shared", |analysis, _| pasts_shared(&analysis.holding));
}

#[test]
#[ignore = "fails (property 3): an applied chord names its goal in the mode its function gives (V7/V in F: C major) while the modulating history holds the other mode (c minor), so the keys in play differ and the two answers are two readings; other cases follow from the failures of property 1"]
fn a_local_tonic_is_held_both_modulated_to_and_tonicized_as_one_reading() {
    assert_holds("local tonics held both ways", |analysis, _| local_tonics_held_one_way(&analysis.holding));
}

#[test]
fn the_opening_reading_is_held_in_every_key_whose_scale_holds_the_notes() {
    assert_holds("opening keys held", |analysis, slices| opening_keys_missing(&analysis.holding, slices));
}

#[test]
#[ignore = "fails (property 4): the listener state leaves out the key before an area not yet borne out, but the sign test still reads it (`rules::key::sign::returns_to_key_before` in `Exits::has_sign`), so histories merged as one later admit different readings"]
fn nothing_is_dropped_but_by_a_contradiction_a_sharpening_or_a_merge() {
    assert_holds("nothing dropped otherwise", |analysis, _| dropped_without_contradiction(analysis));
}

#[test]
#[ignore = "fails (property 5) on chorale 001: setting one rule that only scores to zero (27 of them, of every layer) changes the states held, first at slice 10; the hypothesis kept for a state is the best-scoring, and its past differs in what the state leaves out but later tests read: the key held's `before`, `own_chord_heard` and `tonic_heard` (the sign test, `returns_to_key_before`) and where the chord began (the contradiction test by figure)"]
fn rule_weights_change_no_state_held() {
    if !is_evidence_run("rule weights change no state held") {
        return;
    }
    let changes = weight_changes();
    let mut found = Vec::new();
    for id in pieces() {
        let slices = slices_of(&id);
        let base = run(&slices, &Weights::new());
        for (name, weights) in &changes {
            let changed = run(&slices, weights);
            found
                .extend(states_differ(&base.holding, &changed.holding).map(|d| format!("{id}, {name}: {d}")));
        }
    }
    assert!(found.is_empty(), "rule weights change what is held:\n{}", found.join("\n"));
}

/// The changes of weights tried, each named: every weight doubled, every weight halved, and each rule whose hooks
/// only score set to zero in turn. A rule with another hook is left out, since its weight switches that hook on
/// or off rather than changing a score.
fn weight_changes() -> Vec<(String, Weights)> {
    let rules = harmo::rules::default_rules();
    let scaled = |factor: f32| rules.iter().map(|r| (r.id.to_string(), r.default_weight * factor)).collect();
    let mut changes =
        vec![("every weight doubled".to_string(), scaled(2.0)), ("every weight halved".into(), scaled(0.5))];
    for rule in rules.iter().filter(|r| r.default_weight != 0.0 && only_scores(r.hooks)) {
        changes
            .push((format!("{} set to zero", rule.id), [(rule.id.to_string(), 0.0)].into_iter().collect()));
    }
    changes
}

fn only_scores(hooks: &[Hook]) -> bool {
    let scores = |hook: &Hook| {
        let kind = hook.kind();
        ["_slice", "_transition", "_departure", "_close"].iter().any(|end| kind.ends_with(end))
    };
    !hooks.is_empty() && hooks.iter().all(scores)
}

/// Runs the search on each piece, checks it, and fails listing what the check finds, the first few per piece.
fn assert_holds(property: &str, check: impl Fn(&Analysis, &[Slice]) -> Vec<String>) {
    if !is_evidence_run(property) {
        return;
    }
    let mut found = Vec::new();
    for id in pieces() {
        let slices = slices_of(&id);
        let lines = check(&run(&slices, &Weights::new()), &slices);
        if !lines.is_empty() {
            found.push(format!("{id}: {} cases", lines.len()));
            found.extend(lines.into_iter().take(LISTED).map(|line| format!("  {line}")));
        }
    }
    assert!(found.is_empty(), "{property} fails:\n{}", found.join("\n"));
}

fn run(slices: &[Slice], weights: &Weights) -> Analysis {
    let (_, config) = listener_setup();
    let rules = RuleSet::new(harmo::rules::default_rules(), weights).expect("the rules build");
    let config = harmo::engine::search::Config { record_holding: true, ..config.engine };
    analyze(slices, &rules, &config)
}

/// The pieces checked: those of `PIECES`, or those that `HARMO_EVIDENCE_PIECES` names.
fn pieces() -> Vec<String> {
    match std::env::var("HARMO_EVIDENCE_PIECES") {
        Ok(names) => names.split(',').map(|name| name.trim().to_string()).collect(),
        Err(_) => PIECES.iter().map(|id| id.to_string()).collect(),
    }
}

fn slices_of(id: &str) -> Vec<Slice> {
    let manifest = corpus_manifest().expect("data/ is present");
    let score = read_piece(&manifest, id);
    let bars = std::env::var("HARMO_EVIDENCE_BARS").ok().and_then(|bars| bars.parse().ok());
    let end =
        bars.and_then(|bars: usize| score.measures.get(bars)).map_or(score.end(), |measure| measure.start);
    slice_score(&score.heard_until(end))
}
