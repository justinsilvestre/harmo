//! The key before held after a cadence confirms the key in play (decision 7 of docs/design/listener-state.md, with
//! `--listener-alt-keep-before 1`), checked on real places where a cadence at the end of a section, on the downbeat
//! of its closing short measure (`--short-measures 1`), confirms another key and the music then goes back to the
//! key before: the key of that cadence is no longer offered once the music has gone on in the key before.
//!
//! The setting is seen by the whole process, so these tests are a target of their own, run apart from the others.
//! They are slow, so they run only with `HARMO_EVIDENCE_TESTS` set:
//! `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test key_before -- --test-threads 1`.

#[allow(dead_code)]
#[path = "common.rs"]
mod common;

use common::{corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::meter::ShortMeasures;
use harmo::score::slicing::{Reckoning, slice_score_with};

const RECKONING: Reckoning = Reckoning { short_measures: ShortMeasures::Paired, grid_times: true };

/// In chorale 074 the first phrase ends in D minor on the downbeat of m. 4, before the repeat, and the music goes
/// back to F major at once; at the final tonic, m. 13, F–A–C is not III in D minor.
#[test]
fn the_final_tonic_of_chorale_074_is_not_heard_in_the_relative_minor() {
    let piece = "early-choral-bach-johann-sebastian-chorales-074";
    assert_not_offered(piece, "13", "III in d");
}

/// In K. 284/iii the minor variation ends with a cadence in D minor, and the next variation is in D major; at
/// m. 183, its A major triad is not V in D minor.
#[test]
fn the_major_variation_after_the_minore_in_k284_iii_is_not_heard_in_d_minor() {
    let piece = "piano-sonatas-mozart-wolfgang-amadeus-k284-3";
    assert_not_offered(piece, "183", "V in d");
}

/// Checks that the search that holds a listener state, keeping the key before, does not offer the reading at the
/// downbeat of the measure.
fn assert_not_offered(piece: &str, measure: &str, reading: &str) {
    let Some(manifest) = corpus_manifest().filter(|_| is_evidence_run(piece)) else { return };
    let score = read_piece(&manifest, piece);
    let slices = slice_score_with(&score, RECKONING);
    let index = score.measures.iter().position(|m| m.number == measure).expect("the measure is there");
    let at = slices.iter().position(|s| s.measure == index).expect("the measure sounds");
    let (rules, mut config) = listener_states_setup();
    set_setting(&mut config, "listener_alt_keep_before", 1.0);
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<String> = offered_at(&analysis, &slices, at, &config)
        .into_iter()
        .map(|label| format!("{} in {}", label.figure(), label.key.name()))
        .collect();
    assert!(
        !offered.contains(&reading.to_string()),
        "{piece} m. {measure}: {reading} offered among {offered:?}"
    );
}
