//! End-to-end tests of what `explain` reads at a moment: the readings offered there.

use harmo::engine::path::settled_segments;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo_cli::analyze::{ScoreSearch, search_score};
use harmo_cli::args::Args;
use harmo_cli::explain::moment::Moment;
use std::path::Path;

fn searched() -> (Score, ScoreSearch) {
    let score = read_score(Path::new("../../tests/fixtures/cadence.musicxml")).unwrap();
    let search = search_score(&Args::parse(std::iter::empty()), &score).unwrap();
    (score, search)
}

/// A slice in the middle of the piece.
fn inside_a_span(search: &ScoreSearch) -> usize {
    search.slices.len() / 2
}

#[test]
fn the_readings_offered_at_a_moment_are_those_of_its_own_slice() {
    let (score, search) = searched();
    let at = inside_a_span(&search);
    let settled = settled_segments(&search.analysis, &search.slices);
    let segment = settled.iter().find(|s| s.slices.0 <= at && at < s.slices.1).unwrap();
    let output = Moment { search: &search, score: &score, at }.output(segment);
    assert_eq!(
        output.offered.beam_slice,
        harmo::heard::lagged_slice(&search.slices, at, search.config.offers.offer_lag)
    );
}
