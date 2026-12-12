//! The design of the search that holds hypotheses by evidence (`Config::hold_by_evidence`), checked on short real
//! pieces with the round's combined settings:
//! - **each hearing held once**: no two hypotheses held after a slice hear the same last segment and leave the same
//!   state for every reading proposed next;
//! - **nothing dropped but by a named test**: every reading proposed after a held hypothesis, and every hypothesis
//!   proposed, is held, ruled out by a named test (a contradiction of its chord, an admission hook, the sign of a new
//!   key, the entry of a new chord), or merged into a history that leaves the same state; a safety stop counts as a
//!   failure;
//! - **score decides no survival**: scaling the rule weights, or setting one to zero, changes no set of hearings held,
//!   only their order. These run with the safety stop off.
//!
//! The search records what became of everything it proposed (`Config::record_holding`, see `search::audit`), and the
//! tests read that record. They are slow, so they run only with `HARMO_EVIDENCE_TESTS` set:
//! `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests evidence_properties`.
//! `HARMO_EVIDENCE_PIECES` names other pieces, separated by commas, and `HARMO_EVIDENCE_BARS` limits each piece to
//! its first bars. The pieces come from `data/`, which `tools/prepare_corpus.py` writes.

use crate::common::{corpus_manifest, evidence_config, evidence_rules, is_evidence_run, read_piece};
use harmo::engine::rule::{Hook, Layer};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::audit::{Outcome, SliceAudit};
use harmo::engine::search::{Config, analyze};
use harmo::score::slicing::{Slice, slice_score};
use std::collections::BTreeMap;

/// Short pieces on which the search finishes without its safety stop.
const PIECES: [&str; 3] = [
    "early-choral-bach-johann-sebastian-chorales-001",
    "textbooks-reger-max-modulation-14",
    "textbooks-rimsky-korsakov-nicolai-practical-manual-of-harmony-23a",
];

/// How many rules of each layer are set to zero in turn: those of greatest weight among the rules that only score.
const ZEROED_PER_LAYER: usize = 2;

/// The most cases of each outcome that breaks the design described per piece.
const DESCRIBED: usize = 3;

#[test]
#[ignore = "fails (each hearing held once): the search merges histories only where a segment opens; what kept \
            them apart there (the segment before, the key before an area just begun) is no longer read a slice \
            later, so they go on as copies (chorale 001: 65,913 of 174,143 held are copies)"]
fn each_hearing_is_held_once() {
    let found = each_piece("each hearing held once", &evidence_config(), |id, holding| {
        let twice: usize = holding.iter().map(SliceAudit::held_twice).sum();
        if twice == 0 {
            return Vec::new();
        }
        let held: usize = holding.iter().map(|audit| audit.hearings.len()).sum();
        let slices = holding.iter().filter(|audit| audit.held_twice() > 0).count();
        let mut lines = vec![format!("{id}: {twice} of {held} held again, at {slices} slices")];
        let described = holding.iter().flat_map(|audit| &audit.described_twice).take(DESCRIBED);
        lines.extend(described.map(|line| format!("  {line}")));
        lines
    });
    assert!(found.is_empty(), "hearings held more than once:\n{}", found.join("\n"));
}

#[test]
#[ignore = "fails (nothing dropped but by a named test): unsettled groups bar members other than the best-scoring \
            from opening, and leave them out with `cloud_members_held` off; merging by onward state joins \
            histories that differ in whether the key is unsettled, which the groups read later"]
fn nothing_is_dropped_but_by_a_named_test_or_a_merge_into_the_same_state() {
    let found = each_piece("nothing dropped but by a named test", &evidence_config(), |id, holding| {
        let totals = totals(holding);
        let broken: Vec<_> = totals.iter().filter(|(outcome, _)| outcome.breaks_design()).collect();
        if broken.is_empty() {
            return Vec::new();
        }
        let mut lines = vec![format!("{id}: {totals:?}")];
        for (outcome, _) in broken {
            let name = format!(": {outcome:?}: ");
            let described =
                holding.iter().flat_map(|audit| &audit.described).filter(|line| line.contains(&name));
            lines.extend(described.take(DESCRIBED).map(|line| format!("  {line}")));
        }
        lines
    });
    assert!(found.is_empty(), "dropped without a named test:\n{}", found.join("\n"));
}

#[test]
#[ignore = "fails (score decides no survival): setting one rule to zero changes which member of an unsettled group \
            scores best, and so which hearings are kept and which open new segments"]
fn rule_weights_change_no_set_of_hearings_held() {
    let config = Config { safety_stop: 0, ..evidence_config() };
    assert_weights_change_nothing(&config);
}

#[test]
#[ignore = "fails (score decides no survival): with every member held, the best-scoring member alone still opens \
            new segments in any key, so setting one rule to zero changes what is held"]
fn rule_weights_change_no_set_of_hearings_held_with_unsettled_members_held() {
    let config = Config { safety_stop: 0, cloud_members_held: true, ..evidence_config() };
    assert_weights_change_nothing(&config);
}

fn assert_weights_change_nothing(config: &Config) {
    let changes: Vec<(String, RuleSet)> =
        weight_changes().into_iter().map(|(name, overrides)| (name, evidence_rules(&overrides))).collect();
    let found = each_piece("score decides no survival", config, |id, base| {
        let differ = |(name, rules): &(String, RuleSet)| {
            differences(base, &holding_of(id, config, rules)).map(|d| format!("{id}, {name}: {d}"))
        };
        changes.iter().filter_map(differ).collect()
    });
    assert!(found.is_empty(), "rule weights change what is held:\n{}", found.join("\n"));
}

/// The changes of rule weights tried, each named: every weight doubled, every weight halved, and each of the
/// heaviest rules that only score set to zero.
fn weight_changes() -> Vec<(String, Vec<(String, f32)>)> {
    let rules = harmo::rules::default_rules();
    let scaled = |factor: f32| rules.iter().map(|r| (r.id.to_string(), r.default_weight * factor)).collect();
    let mut changes =
        vec![("every weight doubled".to_string(), scaled(2.0)), ("every weight halved".into(), scaled(0.5))];
    for layer in [Layer::Chord, Layer::Key] {
        let mut scoring: Vec<_> = rules.iter().filter(|r| only_scores(r.hooks, layer)).collect();
        scoring.sort_by(|a, b| b.default_weight.abs().total_cmp(&a.default_weight.abs()));
        for rule in scoring.into_iter().take(ZEROED_PER_LAYER) {
            changes.push((format!("{} set to zero", rule.id), vec![(rule.id.to_string(), 0.0)]));
        }
    }
    changes
}

/// Reports whether a rule's hooks all belong to `layer` and only score: none proposes, admits, keeps or hears a bass.
fn only_scores(hooks: &[Hook], layer: Layer) -> bool {
    let scores = |hook: &Hook| {
        let kind = hook.kind();
        ["_slice", "_transition", "_departure", "_close"].iter().any(|end| kind.ends_with(end))
    };
    !hooks.is_empty() && hooks.iter().all(|hook| hook.layer() == layer && scores(hook))
}

/// Describes where two runs' records first hold different sets of hearings, and at how many slices they differ.
fn differences(base: &[SliceAudit], changed: &[SliceAudit]) -> Option<String> {
    let differ = |(a, b): &(&SliceAudit, &SliceAudit)| a.hearings != b.hearings;
    let slices: Vec<usize> = base.iter().zip(changed).filter(differ).map(|(a, _)| a.slice).collect();
    let first = *slices.first()?;
    let (a, b) = (&base[first].hearings, &changed[first].hearings);
    let only_base = a.iter().filter(|h| !b.contains(h)).count();
    let only_changed = b.iter().filter(|h| !a.contains(h)).count();
    Some(format!(
        "{} slices differ, first {first}: {} held against {} ({only_base} only before, {only_changed} only after)",
        slices.len(),
        a.len(),
        b.len()
    ))
}

/// How often each outcome came about over a piece.
fn totals(holding: &[SliceAudit]) -> BTreeMap<Outcome, usize> {
    let mut totals = BTreeMap::new();
    for (outcome, count) in holding.iter().flat_map(|audit| &audit.outcomes) {
        *totals.entry(*outcome).or_default() += count;
    }
    totals
}

/// Runs the search with `config` and the combined rules on each piece, and collects what `check` finds in its record.
fn each_piece(
    test: &str,
    config: &Config,
    check: impl Fn(&str, &[SliceAudit]) -> Vec<String>,
) -> Vec<String> {
    each_piece_with(test, config, &evidence_rules(&[]), check)
}

fn each_piece_with(
    test: &str,
    config: &Config,
    rules: &RuleSet,
    check: impl Fn(&str, &[SliceAudit]) -> Vec<String>,
) -> Vec<String> {
    if !is_evidence_run(test) {
        return Vec::new();
    }
    pieces().iter().flat_map(|id| check(id, &holding_of(id, config, rules))).collect()
}

/// The pieces checked: those of `PIECES`, or those that `HARMO_EVIDENCE_PIECES` names.
fn pieces() -> Vec<String> {
    match std::env::var("HARMO_EVIDENCE_PIECES") {
        Ok(names) => names.split(',').map(|name| name.trim().to_string()).collect(),
        Err(_) => PIECES.iter().map(|id| id.to_string()).collect(),
    }
}

/// Returns the record of what the search held at each slice of a piece.
fn holding_of(id: &str, config: &Config, rules: &RuleSet) -> Vec<SliceAudit> {
    let slices = slices_of(id);
    let config = Config { record_holding: true, ..config.clone() };
    analyze(&slices, rules, &config).holding
}

fn slices_of(id: &str) -> Vec<Slice> {
    let manifest = corpus_manifest().expect("data/ is present");
    let score = read_piece(&manifest, id);
    let bars = std::env::var("HARMO_EVIDENCE_BARS").ok().and_then(|bars| bars.parse().ok());
    let end =
        bars.and_then(|bars: usize| score.measures.get(bars)).map_or(score.end(), |measure| measure.start);
    slice_score(&score.heard_until(end))
}
