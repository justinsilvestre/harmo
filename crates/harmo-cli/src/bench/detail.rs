//! The figures that `bench` prints beyond the headline: those of the cadences and phrases, and with `--detail`, all of them.

use harmo_bench::report::{self, RunRecord, committed_key, key_status, offer_delay};
use harmo_bench::runner::PieceResult;
use harmo_bench::{bootstrap, cadence, closure, phrase};

/// Prints the cadence and phrase figures: those of the readings offered, which decide, then those of the readings
/// ranked first, for information, each with its changes from the previous run.
pub fn print_cadences(results: &[PieceResult], previous: Option<&RunRecord>) {
    closure::offered::print_offered(&closure::offered::offered_tables(results));
    if let Some(previous) = previous {
        closure::offered::print_offered_changes(results, previous);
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

/// Prints every figure of `bench` in full: the comparison with published systems, the equivalences behind the labels
/// written differently, where two experts differ, the listener's figures, and the practical verdicts, with their
/// changes from the previous run.
pub fn print_detail(
    sets_summary: &[report::SetRecord],
    results: &[PieceResult],
    previous: Option<&RunRecord>,
) {
    report::print_published(sets_summary);
    report::print_equivalence_credits(sets_summary);
    report::print_agreement(sets_summary);
    report::print_listener(sets_summary);
    offer_delay::print_offer_delays(sets_summary);
    key_status::print_key_status(sets_summary);
    committed_key::print_committed_keys(sets_summary, results);
    report::practical::print_practical(sets_summary);
    if let Some(previous) = previous {
        println!();
        bootstrap::coverage::print_layer_coverage_intervals(sets_summary, results, previous);
        bootstrap::practical::print_practical_intervals(sets_summary, results, previous);
        bootstrap::offered::print_offered_intervals(sets_summary, results, previous);
        bootstrap::stability::print_stability_intervals(sets_summary, results, previous);
        bootstrap::delay::print_delay_intervals(sets_summary, results, previous);
    }
}
