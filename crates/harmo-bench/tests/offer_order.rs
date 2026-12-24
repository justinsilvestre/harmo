//! The checks judge which readings are offered at each moment, not the order in which they are listed
//! (docs/measures.md, "Keeping a change"). The order figures (`ORDER_CHECKS`), which judge the order itself, are
//! left out (`ORDER_FIGURES`). Each piece below is benched with the readings offered at each moment, and
//! the readings that stand for each key and chord offered by layer, listed in other orders
//! (`EvalConfig::offer_order`); every figure of the checks, the earned figures, and the verdicts on each reading in
//! the offered lists must stay the same. So must they where the pool that the readings are offered from holds its
//! hypotheses in another order (`OfferConfig::pool_order`): its states
//! and pasts in any order, since that order carries no preference.
//!
//! Where one reading is offered at each moment, all from one reading of the piece, a reading judged as offered
//! (`offered::contexts`) must get the verdicts it gets as a sequence of labels judged as one reading of the piece;
//! `HARMO_ORDER_PIECES` names other pieces for this check, separated by commas.
//!
//! The orders are checked only with `HARMO_EVIDENCE_TESTS` set, since they are slow.

use crate::common::{Setup, corpus_manifest, is_evidence_run, listener_setup};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo_bench::checks::{CHECKS, ORDER_CHECKS};
use harmo_bench::headline::figures::{Figure, PieceCounts, Ratio};
use harmo_bench::judging_point::JudgingPoint;
use harmo_bench::offered::contexts::Offer;
use harmo_bench::offered::lists::OfferedLists;
use harmo_bench::practical::tally::PieceExperts;
use harmo_bench::runner::{BenchPiece, EvalConfig, PieceResult, evaluate_piece, load_pieces, top_frames};
use rayon::prelude::*;
use std::collections::BTreeMap;

/// Pieces with two experts, so that figures 3 and 4 are judged, and a textbook modulation.
const PIECES: [&str; 3] = [
    "early-choral-bach-johann-sebastian-chorales-042",
    "early-choral-bach-johann-sebastian-chorales-006",
    "textbooks-reger-max-modulation-14",
];

/// Pieces whose readings ranked first at the end, judged so, are credited by the rules that look at a label's
/// neighbours: a change of key placed at another chord, a chord applied to the expert's key nearby, and a brief chord
/// left inside the chord around it.
const SEQUENCES: [&str; 3] = [
    "early-choral-monteverdi-claudio-madrigals-book-4-11",
    "early-choral-bach-johann-sebastian-chorales-062",
    "quartets-beethoven-ludwig-van-op059-no2-4",
];

/// The orders tried besides the order offered.
const SEEDS: [u64; 3] = [1, 2, 3];

#[test]
fn no_check_depends_on_the_order_of_the_readings_offered() {
    if is_evidence_run("no_check_depends_on_the_order_of_the_readings_offered") {
        assert_order_free(listener_setup);
    }
}

#[test]
fn no_check_depends_on_the_order_of_the_pool() {
    if is_evidence_run("no_check_depends_on_the_order_of_the_pool") {
        assert_pool_order_free(listener_setup);
    }
}

#[test]
fn one_reading_offered_at_each_moment_is_judged_as_the_sequence_of_them() {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: readings offered alone not checked");
        return;
    };
    let named = std::env::var("HARMO_ORDER_PIECES").ok();
    let ids: Vec<&str> = named.as_deref().map_or(SEQUENCES.to_vec(), |named| named.split(',').collect());
    let entries: Vec<_> = manifest.pieces.iter().filter(|p| ids.contains(&p.id.as_str())).collect();
    let (pieces, errors) = load_pieces(&manifest, &entries);
    assert!(errors.is_empty(), "pieces failed to load: {errors:?}");
    let (rules, offers) = listener_setup();
    let config = EvalConfig { offers, ..EvalConfig::default() };
    let differences: Vec<String> =
        pieces.par_iter().flat_map_iter(|piece| sequence_differences(piece, &rules, &config)).collect();
    assert!(differences.is_empty(), "judged as offered and as a sequence:\n{}", differences.join("\n"));
}

/// The frames of `piece` where the reading ranked first, judged as offered, gets other verdicts than as a sequence.
fn sequence_differences(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<String> {
    let top = top_frames(&analyze(&piece.slices, rules, &config.offers.engine), piece);
    let experts = PieceExperts::new(piece, config);
    let offered = experts.offered_verdicts(&Offer::sequence(&top));
    let sequence = experts.sequence_verdicts(&top);
    let mut differences = Vec::new();
    for (frame, (offered, sequence)) in offered.iter().zip(&sequence).enumerate() {
        if offered.first() != sequence.as_ref() {
            differences.push(format!("{} {frame}: {offered:?} against {sequence:?}", piece.id));
        }
    }
    differences
}

fn assert_order_free(setup: Setup) {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: the order of the readings offered not checked");
        return;
    };
    let entries: Vec<_> = manifest.pieces.iter().filter(|p| PIECES.contains(&p.id.as_str())).collect();
    let (pieces, errors) = load_pieces(&manifest, &entries);
    assert!(errors.is_empty(), "pieces failed to load: {errors:?}");
    let (rules, offers) = setup();
    let mut differences = Vec::new();
    for piece in &pieces {
        let config =
            |offer_order| EvalConfig { offers: offers.clone(), offer_order, ..EvalConfig::default() };
        let offered = evaluate_piece(piece, &rules, &config(None));
        for seed in SEEDS {
            let reordered = evaluate_piece(piece, &rules, &config(Some(seed)));
            differences
                .extend(figures_differing(&offered, &reordered).map(|d| format!("{} {seed}: {d}", piece.id)));
            for point in JudgingPoint::ALL {
                let lists = |result: &PieceResult| result.judged.at(point).lists.clone();
                if let Some(frame) = list_differing(&lists(&offered), &lists(&reordered)) {
                    differences.push(format!(
                        "{} {seed}: the verdicts offered at frame {frame} differ, judged {point:?}",
                        piece.id
                    ));
                }
            }
        }
    }
    assert!(differences.is_empty(), "the order of the readings offered changes:\n{}", differences.join("\n"));
}

fn assert_pool_order_free(setup: Setup) {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: the order of the pool not checked");
        return;
    };
    let entries: Vec<_> = manifest.pieces.iter().filter(|p| PIECES.contains(&p.id.as_str())).collect();
    let (pieces, errors) = load_pieces(&manifest, &entries);
    assert!(errors.is_empty(), "pieces failed to load: {errors:?}");
    let (rules, offers) = setup();
    let mut differences = Vec::new();
    for piece in &pieces {
        let config = |pool_order| EvalConfig {
            offers: OfferConfig { pool_order, ..offers.clone() },
            ..EvalConfig::default()
        };
        let offered = evaluate_piece(piece, &rules, &config(None));
        for seed in SEEDS {
            let reordered = evaluate_piece(piece, &rules, &config(Some(seed)));
            differences
                .extend(figures_differing(&offered, &reordered).map(|d| format!("{} {seed}: {d}", piece.id)));
            for point in JudgingPoint::ALL {
                let lists = |result: &PieceResult| result.judged.at(point).lists.clone();
                if let Some(frame) = list_differing(&lists(&offered), &lists(&reordered)) {
                    differences.push(format!(
                        "{} {seed}: the verdicts offered at frame {frame} differ, judged {point:?}",
                        piece.id
                    ));
                }
            }
        }
    }
    assert!(differences.is_empty(), "the order of the pool changes:\n{}", differences.join("\n"));
}

/// The figures that depend on the order of the readings offered by design, and so are not checked here.
const ORDER_FIGURES: [Figure; 2] = [Figure::FirstAcceptable, Figure::DoubtfulBeforeAcceptable];

#[test]
fn the_order_figures_left_out_are_those_of_the_order_checks() {
    let order: Vec<Figure> = ORDER_CHECKS.iter().map(|check| check.figure).collect();
    assert_eq!(order, ORDER_FIGURES);
    assert!(CHECKS.iter().all(|check| !ORDER_FIGURES.contains(&check.figure)));
}

/// The figures that the checks judge, with the earned figures and the readings offered per moment, leaving out the
/// order figures.
fn judged_figures() -> Vec<(&'static str, Figure)> {
    let checks = CHECKS.iter().map(|check| (check.id, check.figure));
    checks
        .chain([
            ("earned", Figure::Earned),
            ("earned by layer", Figure::LayerEarned),
            ("readings offered per moment", Figure::MeanOffered),
        ])
        .filter(|(_, figure)| !ORDER_FIGURES.contains(figure))
        .collect()
}

/// Names the figures whose ratios differ between the two results.
fn figures_differing<'a>(a: &'a PieceResult, b: &'a PieceResult) -> impl Iterator<Item = String> + 'a {
    let ratios = |result: &PieceResult, figure: Figure, point: JudgingPoint| -> Option<Vec<Ratio>> {
        figure.ratios(&PieceCounts::of_result(result, point))
    };
    let judged = |(name, figure)| JudgingPoint::ALL.map(|point| (name, figure, point));
    judged_figures().into_iter().flat_map(judged).filter_map(move |(name, figure, point)| {
        let (before, after) = (ratios(a, figure, point), ratios(b, figure, point));
        (before != after).then(|| format!("{name}, judged {point:?}: {before:?} against {after:?}"))
    })
}

/// Returns the first frame at which the two offered lists hold different readings or verdicts, whatever their
/// order.
fn list_differing(a: &OfferedLists, b: &OfferedLists) -> Option<usize> {
    let (a, b) = (by_frame(a), by_frame(b));
    let frames = a.keys().chain(b.keys()).copied().collect::<std::collections::BTreeSet<_>>();
    frames.into_iter().find(|frame| a.get(frame) != b.get(frame))
}

/// The readings offered at each frame with their verdicts, each written as a musician reads it, sorted.
fn by_frame(lists: &OfferedLists) -> BTreeMap<usize, Vec<String>> {
    let runs = lists.decode().expect("the offered lists read back");
    let mut frames = BTreeMap::new();
    for run in runs {
        let mut offers: Vec<String> = run.offers.iter().map(|offer| format!("{offer:?}")).collect();
        offers.sort();
        (run.first..run.first + run.length).for_each(|frame| {
            frames.insert(frame, offers.clone());
        });
    }
    frames
}
