//! The design of the search that holds a listener state (`--listener-state 1`, docs/design/listener-state.md),
//! checked on short real pieces through the record of what it held (`Config::record_holding`, see
//! `search::audit::properties`, where each property is described):
//! 1. readings enter only by events;
//! 2. histories leaving the same state are one, with their pasts kept;
//! 3. open questions are one state carrying their answers, each offered;
//! 4. nothing is dropped except by a contradiction, a sharpening, a named test of entry or a merge, and the
//!    safety stop never fires;
//! 5. no score is computed, and none decides anything: setting every rule that only scores to zero, or doubling
//!    every weight, changes no set of states held and no set of readings offered; doing so with the phrase
//!    reader's weights as well changes no cadence and no phrase ending that a reading offered hears; and with scores
//!    forbidden (`harmo::engine::unscored`), any function that computes or compares a score or a fit fails, and what
//!    is held and offered is as it is otherwise; reversing or shuffling the order in which the histories at each
//!    slice are proposed, merged and stored changes no set of states held and no set of readings offered.
//!
//! The causality of what is offered under these settings (property 6) is checked by `prefix_invariance` and
//! `moment_causality`. The same checks on constructed progressions are in the harmo crate's tests.
//!
//! They are slow, so they run only with `HARMO_EVIDENCE_TESTS` set:
//! `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests listener_properties`.
//! `HARMO_EVIDENCE_PIECES` names other pieces, separated by commas, and `HARMO_EVIDENCE_BARS` limits each piece to
//! its first bars. The pieces come from `data/`, which `tools/prepare_corpus.py` writes.

use crate::common::{corpus_manifest, is_evidence_run, listener_setup, listener_states_setup, read_piece};
use harmo::engine::rule::Hook;
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::audit::properties::{
    dropped_without_contradiction, implied_chords_apart, local_tonic_answers_missing,
    local_tonics_without_event, opening_keys_missing, pasts_not_kept, pasts_shared, readings_without_event,
    scores_computed, states_differ, states_held_twice,
};
use harmo::engine::search::listener::order::Order;
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::closure::hear_offered;
use harmo::offers::offered::holders::offered_at;
use harmo::readers::phrase::conditions::{ending_slices_now, ending_slices_top};
use harmo::readers::phrase::melody::melody_of;
use harmo::readers::phrase::score::{WEIGHTS, Weights as PhraseWeights};
use harmo::score::model::Score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::label::Label;
use std::collections::BTreeSet;

/// Short pieces on which the search finishes without its safety stop.
const PIECES: [&str; 3] = [
    "early-choral-bach-johann-sebastian-chorales-001",
    "textbooks-reger-max-modulation-14",
    "textbooks-rimsky-korsakov-nicolai-practical-manual-of-harmony-23a",
];

/// The most cases listed per piece.
const LISTED: usize = 5;

#[test]
fn readings_enter_only_by_events() {
    assert_holds("readings enter only by events", |analysis, slices| {
        [readings_without_event(analysis, slices), local_tonics_without_event(&analysis.holding, slices)]
            .concat()
    });
}

#[test]
fn no_two_hypotheses_held_leave_the_same_state() {
    assert_holds("no state held twice", |analysis, _| states_held_twice(&analysis.holding));
}

#[test]
fn every_history_merged_is_kept_as_a_past() {
    assert_holds("pasts kept", |analysis, _| pasts_not_kept(&analysis.holding, &analysis.layers));
}

#[test]
fn a_merged_hypothesis_never_shares_its_past_with_the_one_held() {
    assert_holds("no past shared", |analysis, _| pasts_shared(&analysis.holding));
}

#[test]
fn both_answers_to_a_local_tonic_are_carried_by_one_state() {
    assert_holds("both answers to a local tonic carried by one state", |analysis, _| {
        local_tonic_answers_missing(&analysis.holding)
    });
}

#[test]
fn the_chords_a_line_implies_are_answers_of_one_state() {
    assert_holds("implied chords one state", |analysis, slices| {
        implied_chords_apart(&analysis.holding, slices)
    });
}

#[test]
fn the_opening_reading_is_held_in_every_key_whose_scale_holds_the_notes() {
    assert_holds("opening keys held", |analysis, slices| opening_keys_missing(&analysis.holding, slices));
}

#[test]
fn nothing_is_dropped_but_by_a_contradiction_a_sharpening_or_a_merge() {
    assert_holds("nothing dropped otherwise", |analysis, _| dropped_without_contradiction(analysis));
}

#[test]
fn no_score_is_computed() {
    assert_holds("no score computed", |analysis, _| scores_computed(analysis));
}

#[test]
fn nothing_held_or_offered_needs_a_score() {
    if !is_evidence_run("nothing held or offered needs a score") {
        return;
    }
    let mut found = Vec::new();
    for id in pieces() {
        let slices = slices_of(&id);
        let base = run(&slices, &Weights::new());
        let forbidden = std::panic::catch_unwind(|| {
            let _forbidden = harmo::engine::unscored::forbid(true);
            let analysis = run(&slices, &Weights::new());
            let offered = offered_sets(&analysis, &slices);
            (analysis, offered)
        });
        let Ok((analysis, offered)) = forbidden else {
            found.push(format!("{id}: a score is computed"));
            continue;
        };
        found.extend(states_differ(&base.holding, &analysis.holding).map(|d| format!("{id}: {d}")));
        let differ = offers_differ(&offered_sets(&base, &slices), &offered);
        found.extend(differ.map(|d| format!("{id}: {d}")));
    }
    assert!(found.is_empty(), "with scores forbidden:\n{}", found.join("\n"));
}

#[test]
fn the_order_of_histories_changes_nothing_held_or_offered() {
    if !is_evidence_run("the order of histories changes nothing held or offered") {
        return;
    }
    let orders = [("reversed", Order::Reversed), ("shuffled", Order::Shuffled(7919))];
    let mut found = Vec::new();
    for id in pieces() {
        let slices = slices_of(&id);
        let base = run(&slices, &Weights::new());
        let offered = offered_sets(&base, &slices);
        for (name, order) in orders {
            let changed = run_in_order(&slices, &Weights::new(), order);
            found
                .extend(states_differ(&base.holding, &changed.holding).map(|d| format!("{id}, {name}: {d}")));
            let differ = offers_differ(&offered, &offered_sets(&changed, &slices));
            found.extend(differ.map(|d| format!("{id}, {name}: {d}")));
        }
    }
    assert!(
        found.is_empty(),
        "the order of histories changes what is held or offered:\n{}",
        found.join("\n")
    );
}

#[test]
fn rule_weights_change_nothing_held_or_offered() {
    if !is_evidence_run("rule weights change nothing held or offered") {
        return;
    }
    let changes = weight_changes();
    let mut found = Vec::new();
    for id in pieces() {
        let slices = slices_of(&id);
        let base = run(&slices, &Weights::new());
        let offered = offered_sets(&base, &slices);
        for (name, weights) in &changes {
            let changed = run(&slices, weights);
            found
                .extend(states_differ(&base.holding, &changed.holding).map(|d| format!("{id}, {name}: {d}")));
            let differ = offers_differ(&offered, &offered_sets(&changed, &slices));
            found.extend(differ.map(|d| format!("{id}, {name}: {d}")));
        }
    }
    assert!(found.is_empty(), "rule weights change what is held or offered:\n{}", found.join("\n"));
}

#[test]
fn no_phrase_ending_needs_a_score() {
    if !is_evidence_run("no phrase ending needs a score") {
        return;
    }
    let mut found = Vec::new();
    for id in pieces() {
        let score = score_of(&id);
        let slices = slice_score(&score);
        let analysis = run(&slices, &Weights::new());
        let (_, config) = listener_states_setup();
        let heard = std::panic::catch_unwind(|| {
            let _forbidden = harmo::engine::unscored::forbid(true);
            let offered = heard_offered(&analysis, &slices, &score, WEIGHTS);
            let now = Heard::moments(&analysis, &slices, config.settled_lag);
            (
                offered,
                ending_slices_now(now, config.offer_lag),
                ending_slices_top(&analysis, &slices, config.offer_lag),
            )
        });
        if heard.is_err() {
            found.push(format!("{id}: a score is computed"));
        }
    }
    assert!(found.is_empty(), "phrase endings with scores forbidden:\n{}", found.join("\n"));
}

#[test]
fn rule_and_phrase_weights_change_no_cadence_or_phrase_ending_offered() {
    if !is_evidence_run("rule and phrase weights change no cadence or phrase ending offered") {
        return;
    }
    let phrase_changes = [phrase_weights_times(0.0), phrase_weights_times(2.0)];
    let mut found = Vec::new();
    for id in pieces() {
        let score = score_of(&id);
        let slices = slice_score(&score);
        let base = heard_offered(&run(&slices, &Weights::new()), &slices, &score, WEIGHTS);
        for ((name, weights), phrase_weights) in weight_changes().iter().zip(phrase_changes) {
            let changed = heard_offered(&run(&slices, weights), &slices, &score, phrase_weights);
            found.extend(offers_differ(&base, &changed).map(|d| format!("{id}, {name}: {d}")));
        }
    }
    assert!(found.is_empty(), "weights change a cadence or phrase ending offered:\n{}", found.join("\n"));
}

/// The phrase reader's weights, each multiplied by `factor`.
fn phrase_weights_times(factor: f32) -> PhraseWeights {
    let w = WEIGHTS;
    PhraseWeights {
        cadence: w.cadence * factor,
        deceptive: w.deceptive * factor,
        fermata: w.fermata * factor,
        gap: w.gap * factor,
        gap_threshold: w.gap_threshold * factor,
        length: w.length * factor,
        typical_length: w.typical_length * factor,
        parallelism: w.parallelism * factor,
    }
}

/// What each reading offered at each slice hears there once settled, as `bench --cadences` judges it: the reading,
/// the cadences arriving and whether it ends a phrase, as a set.
fn heard_offered(
    analysis: &Analysis,
    slices: &[Slice],
    score: &Score,
    weights: PhraseWeights,
) -> Vec<BTreeSet<String>> {
    let (_, config) = listener_states_setup();
    let config = OfferConfig { phrase_weights: weights, ..config };
    let melody = melody_of(score);
    let moments = Heard::moments(analysis, slices, config.settled_lag);
    let moments = moments.map(|heard| heard.with_score(&melody, &score.measures));
    let describe = |h: &harmo::offers::offered::closure::OfferedHearing| {
        let label = &h.label;
        let cadences: Vec<_> = h.cadences_now().map(|c| format!("{:?}", c.kind)).collect();
        format!(
            "{} {} {:?} {cadences:?} ends phrase {}",
            label.key.name(),
            label.figure(),
            label.chord(),
            h.ends_phrase
        )
    };
    hear_offered(moments, &config).iter().map(|hearings| hearings.iter().map(describe).collect()).collect()
}

/// The changes of weights tried, each named: every rule whose hooks only score set to zero at once, and every
/// weight doubled. A rule with another hook keeps its weight where scores are zeroed, since its weight switches
/// that hook on or off rather than changing a score.
fn weight_changes() -> Vec<(String, Weights)> {
    let rules = harmo::rules::default_rules();
    let scoring = rules.iter().filter(|r| r.hooks.iter().all(Hook::only_scores));
    let zeroed = scoring.map(|r| (r.id.to_string(), 0.0)).collect();
    let doubled = rules.iter().map(|r| (r.id.to_string(), r.default_weight * 2.0)).collect();
    vec![("every score set to zero".to_string(), zeroed), ("every weight doubled".to_string(), doubled)]
}

/// The readings offered by the listener states at each slice, as a set.
fn offered_sets(analysis: &Analysis, slices: &[Slice]) -> Vec<BTreeSet<String>> {
    let (_, config) = listener_states_setup();
    let label = |label: Label| format!("{} {} {:?}", label.key.name(), label.figure(), label.chord());
    (0..slices.len())
        .map(|at| offered_at(analysis, slices, at, &config).into_iter().map(label).collect())
        .collect()
}

/// Describes where two runs first offer different sets of readings, and at how many slices they differ.
fn offers_differ(base: &[BTreeSet<String>], changed: &[BTreeSet<String>]) -> Option<String> {
    let slices: Vec<usize> =
        (0..base.len().max(changed.len())).filter(|&s| base.get(s) != changed.get(s)).collect();
    let first = *slices.first()?;
    let (a, b) =
        (base.get(first).cloned().unwrap_or_default(), changed.get(first).cloned().unwrap_or_default());
    Some(format!(
        "offers differ at {} slices, first {first}: only before {:?}; only after {:?}",
        slices.len(),
        a.difference(&b).collect::<Vec<_>>(),
        b.difference(&a).collect::<Vec<_>>()
    ))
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
    run_in_order(slices, weights, Order::Proposed)
}

/// Runs the search taking the histories at each slice in the order given (`search::listener::order`).
fn run_in_order(slices: &[Slice], weights: &Weights, order: Order) -> Analysis {
    let (_, config) = listener_setup();
    let rules = RuleSet::new(harmo::rules::default_rules(), weights).expect("the rules build");
    let config =
        harmo::engine::search::Config { record_holding: true, listener_order: order, ..config.engine };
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
    slice_score(&score_of(id))
}

/// The piece's score, up to the bar that `HARMO_EVIDENCE_BARS` names.
fn score_of(id: &str) -> Score {
    let manifest = corpus_manifest().expect("data/ is present");
    let score = read_piece(&manifest, id);
    let bars = std::env::var("HARMO_EVIDENCE_BARS").ok().and_then(|bars| bars.parse().ok());
    let end =
        bars.and_then(|bars: usize| score.measures.get(bars)).map_or(score.end(), |measure| measure.start);
    score.heard_until(end)
}
