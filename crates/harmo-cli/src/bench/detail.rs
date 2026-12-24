//! The figures that `bench` prints beyond the headline: those of the cadences and phrases, and with `--detail`, all of them.

use harmo_bench::judging_point::JudgingPoint;
use harmo_bench::report::{self, RunRecord, committed_key, key_status, offer_delay};
use harmo_bench::runner::PieceResult;
use harmo_bench::{bootstrap, cadence, closure, key_changes, phrase};

/// Prints the cadence and phrase figures: those of the readings offered, at the end of the piece, which decide, and as
/// the second check, then those of the readings
/// ranked first, for information, each with its changes from the previous run.
pub fn print_cadences(results: &[PieceResult], previous: Option<&RunRecord>, settled_lag: f64) {
    for (point, role) in [(JudgingPoint::End, "decides"), (JudgingPoint::TwoBars, "second check")] {
        let when = format!("{} ({role})", point.text(settled_lag));
        closure::offered::print_offered(&closure::offered::offered_tables(results, point), &when);
        if let Some(previous) = previous {
            closure::offered::print_offered_changes(results, previous, (point, &when));
        }
        key_changes::report::print_key_changes(results, previous, (point, &when));
    }
    println!(
        "
the readings ranked first, for information:"
    );
    cadence::summary::print_cadences(&cadence::summary::summarize_cadences(results));
    phrase::summary::print_phrases(&phrase::summary::summarize_phrases(results));
    closure::intervals::print_closure(&closure::intervals::closure_tables(results));
    if let Some(previous) = previous {
        closure::intervals::print_closure_changes(results, previous);
    }
}

/// Prints every figure of `bench` in full but the comparison with AugmentedNet: the equivalences behind the labels
/// written differently, where two experts differ, the listener's figures, and the practical verdicts, with their
/// changes from the previous run.
pub fn print_detail(
    sets_summary: &[report::SetRecord],
    results: &[PieceResult],
    previous: Option<&RunRecord>,
    settled_lag: f64,
) {
    report::print_equivalence_credits(sets_summary);
    report::print_agreement(sets_summary, settled_lag);
    report::print_listener(sets_summary);
    offer_delay::print_offer_delays(sets_summary);
    key_status::print_key_status(sets_summary);
    committed_key::print_committed_keys(sets_summary, results);
    report::practical::print_practical(sets_summary);
    if let Some(previous) = previous {
        println!();
        for point in JudgingPoint::ALL {
            let when = point.text(settled_lag);
            let judged = (point, when.as_str());
            bootstrap::coverage::print_layer_coverage_intervals(sets_summary, results, previous, judged);
        }
        bootstrap::practical::print_practical_intervals(sets_summary, results, previous);
        bootstrap::offered::print_offered_intervals(sets_summary, results, previous);
        bootstrap::stability::print_stability_intervals(sets_summary, results, previous);
        bootstrap::delay::print_delay_intervals(sets_summary, results, previous);
    }
}
