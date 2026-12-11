//! `harmo differences`: lists where the engine's readings differ from the experts', and saves the alternatives of each piece.

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load, now};
use crate::overrides::load_overrides;
use crate::probe::catalog_with_oracle;
use harmo::engine::ruleset::RuleSet;
use harmo_bench::differences::alternatives_run;
use harmo_bench::differences::offered_summary::OfferedSetDifferences;
use harmo_bench::differences::report_text::offered::print_offered_report;
use harmo_bench::differences::report_text::print_report;
use harmo_bench::differences::summary::{find_differences, summarize};
use std::path::Path;

pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["tune"]);
    let rules = RuleSet::new(catalog_with_oracle(args), &load_overrides(args)?)?;
    let config = eval_config(args)?;
    let pieces = load(args, &sets)?;
    let differences = find_differences(&pieces, &rules, &config);
    let summaries = summarize(&differences, &sets);
    let saved = alternatives_run::save(&differences, now())?;
    match (args.has("ranked-first"), args.has("json")) {
        (true, true) => println!("{}", serde_json::to_string_pretty(&summaries).map_err(|e| e.to_string())?),
        (true, false) => print_report(&summaries),
        (false, true) => {
            let offered: Vec<_> = summaries.iter().map(OfferedSetDifferences::of).collect();
            println!("{}", serde_json::to_string_pretty(&offered).map_err(|e| e.to_string())?)
        }
        (false, false) => print_offered_report(&summaries, config.offers.settled_lag, places(args)?),
    }
    if let Some(previous) = args.value("compare") {
        alternatives_run::print_comparison(
            &summaries,
            &differences,
            &alternatives_run::load(Path::new(previous))?,
        );
    }
    eprintln!("saved the alternatives of each piece to {}", saved.display());
    Ok(())
}

/// Returns how many places `--places` asks for from each kind, or none.
fn places(args: &Args) -> Result<usize, String> {
    let count = args.number("places")?.unwrap_or(0.0);
    let limit = harmo_bench::differences::tally::drawn::DRAWN_LIMIT;
    if count < 0.0 || count.fract() != 0.0 || count as usize > limit {
        return Err(format!("--places expects a whole number from 0 to {limit}"));
    }
    Ok(count as usize)
}
