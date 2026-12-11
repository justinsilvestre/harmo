//! Setup shared by the tests that run the engine on pieces of the corpus.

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
