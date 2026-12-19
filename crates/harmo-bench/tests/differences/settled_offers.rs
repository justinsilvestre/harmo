use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::rules::default_rules;
use harmo::score::frames::{FRAME, frame_slices};
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo_bench::differences::summary::{PieceDifferences, find_differences};
use harmo_bench::equivalence::{ExpertEquivalents, FrameSounds};
use harmo_bench::offered::counts::OfferedCounts;
use harmo_bench::practical::Category;
use harmo_bench::practical::counts::not_acceptable;
use harmo_bench::runner::{BenchPiece, EvalConfig, evaluate_piece, now_frames};
use std::path::Path;

const FIXTURES: [&str; 2] = [
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/cadence.musicxml"),
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/modulation.musicxml"),
];

/// A fixture piece whose expert labels are the readings the engine holds at once, in reverse order, so that the
/// readings offered are judged against labels that often differ from them, and some are listed out of order.
fn piece(path: &str, rules: &RuleSet) -> BenchPiece {
    let score = read_score(Path::new(path)).unwrap();
    let slices = slice_score(&score);
    let frames = (score.end() / FRAME).ceil() as usize;
    let sounds = FrameSounds::new(&slices, &frame_slices(&slices, frames));
    let mut piece = BenchPiece {
        id: path.into(),
        sets: vec![],
        slices,
        measures: score.measures,
        analyses: vec![("main".into(), vec![None; frames])],
        sounds,
        equivalents: vec![],
        cadence_labels: None,
        phrase_ends: None,
        second_phrase_ends: None,
        melody: vec![],
        surface: vec![None; frames],
        thin: vec![false; frames],
    };
    let analysis = analyze(&piece.slices, rules, &EvalConfig::default().offers.engine);
    let at_once = EvalConfig {
        offers: OfferConfig { offer_lag: 0.0, ..OfferConfig::default() },
        ..EvalConfig::default()
    };
    let mut labels = now_frames(&analysis, &piece, frames, &at_once);
    labels.reverse();
    piece.equivalents = vec![ExpertEquivalents::new(&labels, &piece.sounds)];
    piece.analyses[0].1 = labels;
    piece
}

/// The bench's counts of the readings offered and the differences found in the same piece.
fn bench_and_differences(path: &str) -> (OfferedCounts, PieceDifferences) {
    let rules = RuleSet::new(default_rules(), &Weights::new()).unwrap();
    let piece = piece(path, &rules);
    let config = EvalConfig::default();
    let bench = evaluate_piece(&piece, &rules, &config).offered;
    (bench, find_differences(std::slice::from_ref(&piece), &rules, &config).remove(0))
}

#[test]
#[ignore = "the differences counter and the bench disagree on modulation.musicxml under the listener engine; stage 1b"]
fn the_alternatives_by_kind_add_up_to_the_bench_alternatives() {
    for path in FIXTURES {
        let (bench, found) = bench_and_differences(path);
        let total = found.alternatives.total();
        let ours = (total.whole, total.key_unexplained, total.chord_unexplained);
        let (key, chord) =
            (not_acceptable(&bench.alternatives.key), not_acceptable(&bench.alternatives.chord));
        let theirs = (bench.alternatives.whole, key, chord);
        assert_eq!(ours, theirs, "{path}");
    }
}

#[test]
fn the_moments_misordered_by_kind_add_up_to_the_bench_count() {
    for path in FIXTURES {
        let (bench, found) = bench_and_differences(path);
        assert_eq!(found.alternatives.total().misordered, bench.misordered, "{path}");
    }
}

#[test]
fn the_best_offered_agrees_with_the_bench() {
    for path in FIXTURES {
        let (bench, found) = bench_and_differences(path);
        assert_eq!(found.best_offered.best, bench.best.whole, "{path}");
    }
}

#[test]
fn every_frame_with_no_acceptable_reading_has_an_error_kind() {
    for path in FIXTURES {
        let (_, found) = bench_and_differences(path);
        let classified: u64 = found.best_offered.kinds.values().map(|k| k.frames).sum();
        assert_eq!(classified, found.best_offered.best[Category::Unexplained as usize], "{path}");
    }
}
