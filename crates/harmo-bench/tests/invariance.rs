//! That a piece in another key, or cut off halfway, is offered the same readings, on a fixture and, with
//! `HARMO_EVIDENCE_TESTS` set, on real pieces from each corpus. `harmo invariance` runs the same checks on any pieces,
//! with that of note lengths halved, which the engine does not pass.

use crate::common::{PIECES, corpus_manifest, is_evidence_run, listener_setup, read_piece};
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo_bench::invariance::{Change, compare, halved, transposed};
use rayon::prelude::*;
use std::path::Path;

/// The most bars of a real piece that are read, which keeps the test quick.
const BARS: usize = 40;

fn fixture() -> Score {
    read_score(Path::new("../../tests/fixtures/modulation.musicxml")).unwrap()
}

/// The first moment of a score offered other readings under the change, if any.
fn first_difference(score: &Score, change: Change) -> Option<String> {
    let (rules, config) = listener_setup();
    compare(score, change, (&rules, &config)).first_difference.map(|first| format!("{first:?}"))
}

#[test]
fn the_fixture_in_another_key_is_offered_the_same_readings() {
    assert_eq!(first_difference(&fixture(), Change::Transposed), None);
}

#[test]
fn the_fixture_cut_off_halfway_is_offered_the_same_readings() {
    assert_eq!(first_difference(&fixture(), Change::CutHalfway), None);
}

#[test]
fn real_pieces_in_another_key_or_cut_off_halfway_are_offered_the_same_readings() {
    if !is_evidence_run("invariance") {
        return;
    }
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no data/: invariance not checked");
        return;
    };
    let differences: Vec<String> = PIECES
        .par_iter()
        .flat_map(|id| {
            let score = read_piece(&manifest, id).first_bars(BARS);
            let differs = |change| Some(format!("{id} {change:?}: {}", first_difference(&score, change)?));
            [Change::Transposed, Change::CutHalfway].into_iter().filter_map(differs).collect::<Vec<_>>()
        })
        .collect();
    assert!(differences.is_empty(), "other readings are offered:\n{}", differences.join("\n"));
}

#[test]
fn a_piece_three_fifths_higher_sounds_a_minor_third_lower() {
    let (written, higher) = (fixture(), transposed(&fixture(), 3));
    assert_eq!(higher.notes[0].midi - written.notes[0].midi, -3);
}

#[test]
fn a_piece_in_notes_half_as_long_keeps_its_beats_in_the_bar() {
    let (written, half) = (fixture(), halved(&fixture()));
    let beats = |score: &Score| score.measures[0].duration * f64::from(score.measures[0].beat_type);
    assert_eq!(beats(&half), beats(&written));
}
