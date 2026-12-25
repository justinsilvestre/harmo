//! Moment causality: what is offered for a moment reads only what has been heard by the point it is reported at.
//!
//! The readings offered for a moment are reported some time after it: the offer lag at the time, and the settled
//! lag once settled, as `bench` judges them. What is offered then is the listener's understanding of the moment
//! once they have heard up to that point, the report slice: the slices up to it, and the beams and hypotheses
//! stored by it. The rules that add to or leave out of what is offered may read anything heard by the report
//! slice, including notes after the moment and the keys an interpretation holds after the moment up to the report
//! slice, since that looks back from the report point. They may read nothing after it: no note of a later slice,
//! no later beam or hypothesis, no key an interpretation holds later, and not the ranking settled once the whole
//! piece has been heard.
//!
//! The prefix-invariance test cannot see a rule that crosses this line. It compares a run on the whole piece with
//! runs on the piece cut off at a few points, and checks a moment only where it is reported before the cut, so the
//! music and beams between the report slice and the cut are present in both of its runs.
//!
//! For real pieces from each corpus, the engine runs once. For each report slice, the readings offered (whole and
//! by layer, at the offer lag and once settled) for every moment reported there are read twice: once from the full
//! analysis and music, and once from what has been heard by the report slice alone, with the notes of every later
//! slice taken away and the analysis cut to what the search had stored by then (`Analysis::heard_by`). The two must
//! be the same, and reading from what has been heard must not panic.
//!
//! The states stored by the report slice were formed by rules that may have listened past it, as far as the search
//! recorded (`Heard::given_through`). So for some report slices the search runs again on the slices up to the one
//! recorded and no others, and must offer the same.
//!
//! The tests are slow, so they run only with `HARMO_EVIDENCE_TESTS` set.
//!
//! The pieces come from `data/`, which `tools/prepare_corpus.py` writes. Without it the test does nothing.

use crate::common::{PIECES, Setup, corpus_manifest, is_evidence_run, listener_setup, read_piece};
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::{Heard, lagged_slice};
use harmo::offers::config::OfferConfig;
use harmo::offers::layer::heard::layer_offers_heard;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::by_states::Given;
use harmo::offers::offered::holders::{offered_from, offered_given};
use harmo::offers::preferred::preferred;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::label::Label;
use harmo_bench::manifest::Manifest;
use rayon::prelude::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The most bars of a piece that are read, which keeps the test quick.
const BARS: usize = 40;

/// How many report slices of a piece the search runs again for, evenly spread.
const SEARCHED_AGAIN: usize = 12;

/// The most differences listed for one piece.
const LISTED: usize = 3;

#[test]
fn what_is_offered_for_a_moment_reads_nothing_after_its_report_slice() {
    if is_evidence_run("moment causality") {
        assert_moment_causality(listener_setup);
    }
}

fn assert_moment_causality(setup: Setup) {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no data/: moment causality not checked");
        return;
    };
    let differences: Vec<String> =
        PIECES.par_iter().flat_map(|id| piece_differences(&manifest, id, setup)).collect();
    assert!(differences.is_empty(), "offers read past their report slice:\n{}", differences.join("\n"));
}

/// Returns the first moments of the piece whose offers change when read from what has been heard by their
/// report slice alone.
fn piece_differences(manifest: &Manifest, id: &str, setup: Setup) -> Vec<String> {
    let score = read_piece(manifest, id);
    let end = score.measures.get(BARS).map_or(score.end(), |measure| measure.start);
    let slices = slice_score(&score.heard_until(end));
    let (rules, config) = setup();
    let analysis = analyze(&slices, &rules, &config.engine);
    let configs = [("at the time", config.clone()), ("settled", config.settled())];
    let reports = configs.each_ref().map(|(_, config)| report_slices(&slices, config.offer_lag));
    let mut found = vec![];
    for step in 0..SEARCHED_AGAIN {
        let last = step * slices.len() / SEARCHED_AGAIN;
        let given = Heard::through(&analysis, &slices, last, last).given_through();
        let known = &slices[..=given];
        let again = analyze(known, &rules, &config.engine);
        for ((when, config), reports) in configs.iter().zip(&reports) {
            for at in (0..=last).filter(|&at| reports[at] == last) {
                let (full, again) =
                    (offers(&analysis, &slices, at, config), offers(&again, known, at, config));
                for ((what, with), (_, without)) in full.iter().zip(&again).filter(|(a, b)| a != b) {
                    found.push(format!(
                        "{id}: slice {at} ({:.2}), {what} {when}, which can be given once slice {given} is heard\n  \
                         from the whole piece: {with}\n  from the music up to then: {without}",
                        slices[at].start
                    ));
                }
            }
        }
    }
    for last in 0..slices.len() {
        let heard_slices = without_notes_after(&slices, last);
        let heard_analysis = analysis.heard_by(last);
        for ((when, config), reports) in configs.iter().zip(&reports) {
            for at in (0..=last).filter(|&at| reports[at] == last) {
                let full = offers(&analysis, &slices, at, config);
                let heard =
                    catch_unwind(AssertUnwindSafe(|| offers(&heard_analysis, &heard_slices, at, config)));
                let place = format!("{id}: slice {at} ({:.2}) reported at slice {last}", slices[at].start);
                let Ok(heard) = heard else {
                    found.push(format!("{place}: reading the offers {when} from what was heard panicked"));
                    continue;
                };
                for ((what, with), (_, without)) in full.iter().zip(&heard).filter(|(a, b)| a != b) {
                    found.push(format!(
                        "{place}, {what} {when}\n  from everything:   {with}\n  from what is heard: {without}"
                    ));
                }
            }
        }
    }
    found.truncate(LISTED);
    found
}

/// Returns the slice at which each slice's offers are reported, `lag` quarter notes after it.
fn report_slices(slices: &[Slice], lag: f64) -> Vec<usize> {
    (0..slices.len()).map(|at| lagged_slice(slices, at, lag)).collect()
}

/// Returns the slices with the notes of every slice after `last` taken away.
fn without_notes_after(slices: &[Slice], last: usize) -> Vec<Slice> {
    let blind = |(index, slice): (usize, &Slice)| {
        let notes = if index > last { vec![] } else { slice.notes.clone() };
        Slice { notes, ..slice.clone() }
    };
    slices.iter().enumerate().map(blind).collect()
}

/// Describes the readings offered for slice `at`, whole, and keys, chords and numerals by layer, from the beam the
/// configuration's offer lag after it.
fn offers(
    analysis: &Analysis,
    slices: &[Slice],
    at: usize,
    config: &OfferConfig,
) -> [(&'static str, String); 5] {
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    let whole = OfferPool::heard(&heard).map(|pool| offered_from(&heard, &pool, config));
    let layers = layer_offers_heard(&heard, config);
    let given = OfferPool::for_offers(&heard, config).map(|pool| offered_given(&heard, &pool, config));
    let reasons = given.map(|given| {
        let labels: Vec<Label> = given.iter().map(Given::label).collect();
        (labels, preferred(&heard, &given, config))
    });
    [
        ("readings offered whole", format!("{whole:?}")),
        ("readings preferred", format!("{reasons:?}")),
        ("keys offered by layer", format!("{:?}", layers.keys)),
        ("chords offered by layer", format!("{:?}", layers.chords)),
        ("numerals offered by layer", format!("{:?}", layers.numerals)),
    ]
}
