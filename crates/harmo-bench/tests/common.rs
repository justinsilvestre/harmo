//! Setup shared by the tests that run the engine on pieces of the corpus.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_at;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo::theory::label::Label;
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
    Manifest::load(Path::new("../../data")).ok()
}

/// Reads the score of the piece `id`.
pub fn read_piece(manifest: &Manifest, id: &str) -> Score {
    let entry = manifest.pieces.iter().find(|p| p.id == id).expect("the piece is in the manifest");
    read_score(&manifest.root.join(&entry.score)).expect("the score reads")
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
    (RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).unwrap(), OfferConfig::default())
}

/// Returns the readings offered once settled at the slice that begins at `(bar, beat)` of the piece `id`, beats
/// counted in quarter notes, the piece heard up to the bar `until`, or to its end where that is none; `None` without
/// the corpus.
pub fn offered_settled(id: &str, until: Option<&str>, (bar, beat): (&str, f64)) -> Option<Vec<Label>> {
    let score = read_piece(&corpus_manifest()?, id);
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&until.map_or(score.clone(), |until| score.heard_until(bar_start(until))));
    let start = bar_start(bar) + beat - 1.0;
    let at =
        slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there");
    let (rules, config) = listener_setup();
    Some(offered_at(&analyze(&slices, &rules, &config.engine), &slices, at, &config.settled()))
}
