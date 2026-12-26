//! The reasons told of the readings offered agree with those of `harmo::considered`, and their counts with the bench's.

mod faults;
mod notes;
mod tally;

use crate::common::{corpus_manifest, listener_setup};
use harmo::considered::{Passed, Step, considered};
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::label::Label;
use harmo_bench::doubtful::chord_origin::ChordOrigin;
use harmo_bench::doubtful::key_origin::{KeyOrigin, Role};
use harmo_bench::doubtful::notes::HeardIn;
use harmo_bench::doubtful::{Rules, Told, tell};
use harmo_bench::judging_point::JudgingPoint;
use harmo_bench::offered::lists::parse_key;
use harmo_bench::practical::Category;
use harmo_bench::runner::{BenchPiece, EvalConfig, PieceResult, evaluate_piece, load_pieces};

const PIECE: &str = "early-choral-bach-johann-sebastian-chorales-011";

/// A piece with its evaluation and what is told of it, or nothing where the corpus is absent.
fn told_of_piece() -> Option<(BenchPiece, PieceResult, Vec<Told>)> {
    let manifest = corpus_manifest()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == PIECE)?;
    let piece = load_pieces(&manifest, &[entry]).0.pop()?;
    let (rules, config) = (listener_setup().0, EvalConfig::default());
    let result = evaluate_piece(&piece, &rules, &config);
    let setup = (&rules, &config, JudgingPoint::End);
    let told = tell((&piece, &[]), &result.judged.at_end.lists, setup).unwrap();
    Some((piece, result, told))
}

#[test]
fn the_doubtful_readings_add_up_to_the_benchs() {
    let Some((_, result, told)) = told_of_piece() else { return };
    let doubtful: usize = told.iter().filter(|told| told.is_doubtful()).map(|told| told.frames).sum();
    let every = result.judged.at_end.counts.every.whole;
    let of = |category: Category| every[category as usize];
    assert_eq!(doubtful as u64, of(Category::Tendency) + of(Category::Unexplained));
}

#[test]
fn every_doubtful_key_and_chord_has_a_fault() {
    let Some((_, _, told)) = told_of_piece() else { return };
    let has_faults = |told: &Told| {
        let is_doubtful = |verdict: usize| !told.verdicts[verdict].is_acceptable();
        told.key_fault.is_some() == is_doubtful(1) && told.chord_fault.is_some() == is_doubtful(2)
    };
    assert!(!told.is_empty() && told.iter().all(has_faults));
}

#[test]
fn the_rule_that_let_a_reading_in_is_the_one_that_the_table_gives() {
    let Some((piece, _, told)) = told_of_piece() else { return };
    let (rules, mut config) = (listener_setup().0, EvalConfig::default());
    config.offers.engine.record_decisions = true;
    let config = JudgingPoint::End.config(&config);
    let analysis = analyze(&piece.slices, &rules, &config.offers.engine);
    for told in told.iter().filter(|told| told.rules.offered == "held") {
        let time = told.frame as f64 * harmo::score::frames::FRAME;
        let at = piece.slices.partition_point(|slice| slice.start <= time + 1e-6) - 1;
        let heard = Heard::at(&analysis, &piece.slices, at, config.offers.offer_lag);
        let rows = considered(&heard, &rules, &config.offers, &[]);
        let row = rows.iter().find(|row| row.is_offered() && row.reading == told.reading).unwrap();
        let let_in = row.passed.iter().find(|passed| passed.step() == Step::LetIn).map(Passed::rule);
        if row.through.is_none() {
            assert_eq!(let_in, Some(told.rules.let_in), "{} at {}", told.reading.figure(), told.place);
        }
    }
}

/// A label written with its key, its chord's root and quality, and its bass.
fn label(key: &str, root: &str, quality: Quality) -> Label {
    let root = tpc_from_name(root).unwrap();
    Label::new(parse_key(key).unwrap(), None, Chord::new(root, quality), root)
}

/// A reading of ii in C where the expert has I, whose notes sound together at the moment and leave as many outside as those of any
/// other reading.
fn doubtful_reading() -> Told {
    let key = KeyOrigin {
        role: Role::Held,
        since: 8.0,
        by: "key.first_chord",
        entered_on_acceptable_chord: true,
        experts_left: Some(0.0),
        experts_key: Role::Held,
        offered_soon: false,
    };
    let chord = ChordOrigin {
        since: 0.0,
        until: 1.0,
        acceptable_before: false,
        acceptable_after: false,
        heard_in: HeardIn::Moment,
        sounds_whole: true,
        another_stated: false,
        outside: 0,
        outside_experts: 0,
        outside_level: 0,
        another_holds_more: false,
    };
    Told {
        place: "1.1".into(),
        frame: 0,
        frames: 8,
        reading: label("C", "D", Quality::Minor),
        expert: label("C", "C", Quality::Major),
        verdicts: [Category::Unexplained, Category::Right, Category::Unexplained],
        acceptable: 1,
        standing: Some(harmo_bench::offered::order::Standing::Above),
        stated: 8,
        rules: Rules {
            suggested: "chord.propose_templates".into(),
            let_in: "key.held",
            borne_out: "pool.borne_out",
            offered: "held",
        },
        key,
        chord,
        judged: None,
        key_fault: None,
        chord_fault: None,
    }
}
