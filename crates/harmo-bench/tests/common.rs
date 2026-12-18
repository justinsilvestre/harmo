//! Setup shared by the tests that run the engine on pieces of the corpus.

use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::Config;
use harmo::offers::config::OfferConfig;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo_bench::manifest::Manifest;
use std::path::Path;

/// One piece from each corpus of `tune`, as the manifest names it.
pub const PIECES: [&str; 10] = [
    "early-choral-bach-johann-sebastian-chorales-011",
    "textbooks-aldwell-edward-harmony-and-voice-leading-2a",
    "openscore-liedercorpus-bonis-mel-allons-prier",
    "quartets-beethoven-ludwig-van-op018-no1-2",
    "piano-sonatas-mozart-wolfgang-amadeus-k279-2",
    "piano-sonatas-beethoven-ludwig-van-op002-no2-1",
    "variations-and-grounds-mozart-wolfgang-amadeus-k353",
    "quartets-haydn-franz-joseph-op20-no6-3",
    "keyboard-other-bach-johann-sebastian-the-well-tempered-clavier-i-01",
    "keyboard-other-chopin-frederic-preludes-op-28-20",
];

/// Returns the manifest of the corpus in the workspace's `data/`, which `tools/prepare_corpus.py` writes, if
/// it is there.
pub fn corpus_manifest() -> Option<Manifest> {
    Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()
}

/// Reads the score of the piece `id`.
pub fn read_piece(manifest: &Manifest, id: &str) -> Score {
    let entry = manifest.pieces.iter().find(|p| p.id == id).expect("the piece is in the manifest");
    read_score(&manifest.root.join(&entry.score)).expect("the score reads")
}

/// Holds the process-wide trial settings of the listener (`search::listener::alternative`, which each search sets as it
/// starts) for one test: a test that analyses with settings other than its neighbours' takes this for its whole body,
/// so that no other such test changes them mid-search.
pub fn alternatives_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Whether the tests of the search that holds hypotheses by evidence run: they are slow, so they run only with the
/// environment variable `HARMO_EVIDENCE_TESTS` set.
pub fn is_evidence_run(test: &str) -> bool {
    let on = std::env::var_os("HARMO_EVIDENCE_TESTS").is_some();
    if !on {
        eprintln!("HARMO_EVIDENCE_TESTS not set: {test} not checked");
    }
    on
}

/// The settings of the round's combined build of the search that holds hypotheses by evidence.
pub fn evidence_config() -> Config {
    Config {
        hold_by_evidence: true,
        contradiction_test: 3,
        chord_entry: true,
        key_entry_sign: true,
        cloud_keys: true,
        cloud_chords: true,
        cloud_members_held: false,
        ..Config::default()
    }
}

/// The rule weights and parameters of the combined build, with `overrides` added.
pub fn evidence_rules(overrides: &[(String, f32)]) -> RuleSet {
    let params = [("key.held_departure.at_next_chord", 1.0), ("key.area_duration.within_phrase", 1.0)];
    let mut weights: Weights = params.iter().map(|(name, value)| (name.to_string(), *value)).collect();
    weights.extend(overrides.iter().cloned());
    RuleSet::new(harmo::rules::default_rules(), &weights).expect("the rules build")
}

/// Builds the rules and settings that a test runs the engine with.
pub type Setup = fn() -> (RuleSet, OfferConfig);

/// The default rules and settings.
pub fn default_setup() -> (RuleSet, OfferConfig) {
    (RuleSet::new(harmo::rules::default_rules(), &Weights::new()).unwrap(), OfferConfig::default())
}

/// The rules and settings of the combined build of the search that holds hypotheses by evidence.
pub fn evidence_setup() -> (RuleSet, OfferConfig) {
    (evidence_rules(&[]), OfferConfig { engine: evidence_config(), ..OfferConfig::default() })
}

/// The default rules, and the settings of the search that holds a listener state as `--listener-state 1` sets
/// them.
pub fn listener_setup() -> (RuleSet, OfferConfig) {
    let mut config = OfferConfig::default();
    harmo::offers::settings::set_setting(&mut config, "listener_state", 1.0);
    (RuleSet::new(harmo::rules::default_rules(), &Weights::new()).unwrap(), config)
}

/// The settings of `listener_setup`, with the readings offered by the listener states (`--offer-by-states 1`).
pub fn listener_states_setup() -> (RuleSet, OfferConfig) {
    let (rules, config) = listener_setup();
    (rules, OfferConfig { offer_by_states: true, ..config })
}
