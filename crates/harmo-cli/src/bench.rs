//! `harmo bench`: evaluates the rules on the benchmark sets, compares the run with the previous one, and saves it.

mod detail;

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load, now};
use crate::overrides::load_overrides;
use crate::probe::catalog_with_oracle;
use harmo::engine::ruleset::RuleSet;
use harmo_bench::report::checks::check_changes;
use harmo_bench::report::headline::{DETAIL, Headline, print_headline, print_order_share};
use harmo_bench::report::summary::print_summary;
use harmo_bench::report::{self, RunRecord};
use harmo_bench::run_comparison::{RunComparison, ThisRun, print_comparison};
use harmo_bench::runner::{EvalConfig, evaluate};
use harmo_bench::settings::settings_of;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["test"]);
    let rules = RuleSet::new(catalog_with_oracle(args), &load_overrides(args)?)?;
    let config = EvalConfig { measure_offer_delays: true, ..eval_config(args)? };
    let pieces = load(args, &sets)?;
    let started = Instant::now();
    let results = evaluate(&pieces, &rules, &config);
    let seconds = started.elapsed().as_secs_f64();
    let sets_summary = report::summarize(&results, &sets);
    let previous_path =
        args.value("compare").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("runs/latest.json"));
    let previous =
        report::load(&previous_path).inspect_err(|e| println!("nothing to compare with: {e}")).ok();
    let settings = settings_of(&config);
    let weights = rules.rules.iter().zip(&rules.weights).map(|(r, w)| (r.id.to_string(), *w)).collect();
    let params = rules.overridden_params().into_iter().collect();
    let mut headline = Headline::new(&results, previous.as_ref(), headline_sets(&args.values("set"), &sets));
    if let Some(previous) = &previous {
        let pieces = results.iter().map(|r| r.id.as_str()).collect();
        let this_run =
            ThisRun { settings: &settings, weights: &weights, params: &params, sets: &sets, pieces };
        let comparison = RunComparison::new(previous, &this_run);
        print_comparison(&previous_path.display().to_string(), previous, &comparison);
        headline.not_comparable = comparison.reasons_not_comparable();
    }
    if args.has("detail") {
        print_headline(&headline);
    } else {
        print_summary(&headline);
    }
    if let Some(path) = args.value("checks-json") {
        let changes = serde_json::to_string_pretty(&check_changes(&headline)).map_err(|e| e.to_string())?;
        std::fs::write(path, changes).map_err(|e| format!("cannot write {path}: {e}"))?;
    }
    harmo_probes::expert_context::print_tallies();
    if config.measure_cadences {
        detail::print_cadences(&results, previous.as_ref());
    }
    if args.has("detail") {
        print_order_share(&headline);
        detail::print_detail(&sets_summary, &results, previous.as_ref());
        let slices: usize = results.iter().map(|r| r.slices).sum();
        println!("\nanalyzed {} pieces ({slices} slices) in {seconds:.2}s", results.len());
        report::print_timing(&results);
        let named: Vec<String> =
            headline_sets(&args.values("set"), &sets).into_iter().map(|(set, _)| set).collect();
        harmo_bench::search_census::print_census(&results, &named);
        harmo::engine::search::state_census::print();
    } else {
        println!("\n{DETAIL}");
    }
    let record = RunRecord {
        label: args.value("label").unwrap_or("run").to_string(),
        timestamp: now(),
        seconds,
        settings,
        weights,
        params,
        sets: sets_summary,
        pieces: report::piece_records(&results),
    };
    let path = PathBuf::from(format!("runs/{}-{}.json", record.timestamp, record.label));
    report::save(&record, &path)?;
    report::save(&record, Path::new("runs/latest.json"))?;
    println!("saved {}", path.display());
    if harmo::engine::search::state_census::is_on() {
        harmo::engine::search::state_census::print();
    }
    if let Some(frames) = args.value("frames") {
        let table = harmo_bench::frame_table::table(&pieces, &record)?;
        std::fs::write(frames, table).map_err(|e| format!("cannot write {frames}: {e}"))?;
        println!("wrote the labels and readings offered at each labelled frame to {frames}");
    }
    Ok(())
}

/// Returns the sets that `bench` reports on, as named on the command line with `tune` first,
/// each with its collections among the sets evaluated.
fn headline_sets(named: &[String], evaluated: &[String]) -> Vec<(String, Vec<String>)> {
    let parent = |name: &str| match name {
        "test" => "anet-test".to_string(),
        "dev" => "anet-validation".to_string(),
        other => other.to_string(),
    };
    let mut sets: Vec<String> = if named.is_empty() {
        vec!["anet-test".to_string()]
    } else {
        named.iter().map(|n| parent(n)).collect()
    };
    sets.sort_by_key(|set| set != "tune");
    let collections = |set: &String| {
        let prefix = format!("{set}-");
        evaluated.iter().filter(|name| name.starts_with(&prefix)).cloned().collect()
    };
    sets.iter().map(|set| (set.clone(), collections(set))).collect()
}
