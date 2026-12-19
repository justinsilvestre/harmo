//! Setup shared by the tests that run the engine on pieces of the corpus.

use harmo::engine::ruleset::{RuleSet, Weights};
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

/// Whether the slow tests of the search on whole pieces run: they run only with the environment variable
/// `HARMO_EVIDENCE_TESTS` set.
pub fn is_evidence_run(test: &str) -> bool {
    let on = std::env::var_os("HARMO_EVIDENCE_TESTS").is_some();
    if !on {
        eprintln!("HARMO_EVIDENCE_TESTS not set: {test} not checked");
    }
    on
}

/// Builds the rules and settings that a test runs the engine with.
pub type Setup = fn() -> (RuleSet, OfferConfig);

/// The default rules and settings.
pub fn listener_setup() -> (RuleSet, OfferConfig) {
    (RuleSet::new(harmo::rules::default_rules(), &Weights::new()).unwrap(), OfferConfig::default())
}

/// The settings of `listener_setup`, with the readings offered by the listener states (`--offer-by-states 1`).
pub fn listener_states_setup() -> (RuleSet, OfferConfig) {
    let (rules, config) = listener_setup();
    (rules, OfferConfig { offer_by_states: true, ..config })
}
