//! Slice times placed on a binary grid (`Reckoning::grid_times`), checked on a real place where it decides what the
//! search that holds a listener state offers: notes written a beat apart after triplets, which the score's reader
//! reckons a little further apart, fall within the look-ahead.
//!
//! It is slow, so it runs only with `HARMO_EVIDENCE_TESTS` set:
//! `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests grid_times`.

use crate::common::{corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::score::slicing::{Reckoning, slice_score_with};

const PIECE: &str = "quartets-beethoven-ludwig-van-op095-1";

/// In op. 95/i, m. 96, G–B♭–E–C sounds with A6 above it, which steps down to G6 a beat later after triplets: the
/// dominant seventh of F over G, V43 in F, with an appoggiatura.
#[test]
fn the_dominant_seventh_under_an_appoggiatura_is_offered_in_op_95_i() {
    let Some(manifest) = corpus_manifest().filter(|_| is_evidence_run(PIECE)) else { return };
    let score = read_piece(&manifest, PIECE);
    let slices = slice_score_with(&score, Reckoning { grid_times: true, ..Reckoning::default() });
    let measure = score.measures.iter().position(|m| m.number == "96").expect("the measure is there");
    let at = slices.iter().position(|s| s.measure == measure).expect("the measure sounds");
    let (rules, config) = listener_states_setup();
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<String> = offered_at(&analysis, &slices, at, &config)
        .into_iter()
        .map(|label| format!("{} in {}", label.figure(), label.key.name()))
        .collect();
    assert!(offered.contains(&"V43 in F".to_string()), "V43 in F not offered among {offered:?}");
}
