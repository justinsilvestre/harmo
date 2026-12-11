//! End-to-end tests of what `explain` reads at a moment: the readings offered there and why a reading is not.

use harmo::engine::path::settled_segments;
use harmo::engine::search::KeptReading;
use harmo::heard::Heard;
use harmo::offers::offer::pool::OfferPool;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::theory::label::Label;
use harmo_cli::analyze::{ScoreSearch, search_score, search_score_with};
use harmo_cli::args::Args;
use harmo_cli::explain::moment::Moment;
use std::path::Path;

fn searched() -> (Score, ScoreSearch) {
    let score =
        read_score(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/cadence.musicxml")))
            .unwrap();
    let search = search_score(&Args::parse(std::iter::empty()), &score).unwrap();
    (score, search)
}

/// A slice in the middle of the piece.
fn inside_a_span(search: &ScoreSearch) -> usize {
    search.slices.len() / 2
}

/// The labels the pool holds at a slice, best first, once each.
fn pool_labels(search: &ScoreSearch, at: usize) -> Vec<Label> {
    let heard = Heard::at(&search.analysis, &search.slices, at, search.config.offers.offer_lag);
    let pool = OfferPool::heard(&heard).unwrap();
    let mut labels: Vec<Label> = Vec::new();
    for label in pool.hypotheses.iter().filter_map(|&n| heard.reading_at(n, at)) {
        if !labels.contains(&label) {
            labels.push(label);
        }
    }
    labels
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

#[test]
fn a_reading_held_below_the_offer_is_reported_as_held_with_its_gap() {
    let (score, search) = searched();
    let at = inside_a_span(&search);
    let moment = Moment { search: &search, score: &score, at };
    let offered = moment.output(&settled_segments(&search.analysis, &search.slices)[0]).offered;
    let names: Vec<(String, String)> =
        offered.joint.iter().map(|o| (o.reading.figure.clone(), o.reading.key.clone())).collect();
    let is_offered = |l: &Label| names.contains(&(l.figure(), l.key.name()));
    let held = pool_labels(&search, at).into_iter().find(|l| !is_offered(l)).expect("a reading not offered");
    let unoffered = moment.unoffered(&|label: &Label| *label == held, &|_| None);
    assert!(unoffered.status == "held" && unoffered.gap.is_some_and(|gap| gap > 0.0));
}

#[test]
fn a_reading_no_hypothesis_holds_is_reported_as_never_held() {
    let (score, search) = searched();
    let at = inside_a_span(&search);
    let moment = Moment { search: &search, score: &score, at };
    assert_eq!(moment.unoffered(&|_: &Label| false, &|_| None).status, "never_held");
}

#[test]
fn a_search_keeping_a_reading_holds_one_that_pruning_dropped_as_it_was_proposed() {
    let (score, search) = searched();
    let (at, label) = (0..search.slices.len())
        .find_map(|at| {
            let pruned = search.analysis.pruned[at].iter().find(|p| p.segment.heard.start as usize == at)?;
            Some((at, pruned.segment.label()))
        })
        .expect("a reading dropped as it was proposed");
    let kept = KeptReading { slice: at, label };
    let keeping = search_score_with(&Args::parse(std::iter::empty()), &score, |config| {
        config.offers.engine.kept_reading = Some(kept);
    })
    .unwrap();
    let heard = Heard::through(&keeping.analysis, &keeping.slices, at, at);
    let beam = heard.latest_beam().unwrap();
    assert!(beam.iter().any(|h| heard.reading_at(h, at) == Some(label)));
}
