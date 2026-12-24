//! `harmo bench`: evaluates the rules on the benchmark sets, compares the run with the previous one, and saves it.

mod detail;

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load, now};
use crate::overrides::load_overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::rules::default_rules;
use harmo_bench::judging_point::{ByPoint, JudgingPoint};
use harmo_bench::report::headline::{DETAIL, Headline, print_headline, print_order_share};
use harmo_bench::report::published::print_published;
use harmo_bench::report::second_check::SecondCheck;
use harmo_bench::report::summary::print_summary;
use harmo_bench::report::{self, RunRecord};
use harmo_bench::run_comparison::{RunComparison, ThisRun, print_comparison};
use harmo_bench::runner::{EvalConfig, evaluate};
use harmo_bench::settings::settings_of;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["test"]);
    let rules = RuleSet::new(default_rules(), &load_overrides(args)?)?;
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
    let switches = rules.rules.iter().zip(&rules.on).map(|(r, on)| (r.id.to_string(), *on)).collect();
    let params = rules.overridden_params().into_iter().collect();
    let beside_path = args.value("beside").map(PathBuf::from);
    let beside = match &beside_path {
        Some(path) => Some(report::load(path).map_err(|e| format!("cannot read the run beside: {e}"))?),
        None => None,
    };
    if let Some(why) = beside.as_ref().and_then(|run| run.why_not_judged_at(JudgingPoint::End)) {
        return Err(format!("the run beside cannot be shown: {why}"));
    }
    let mut headlines = ByPoint::from_fn(|point| {
        Headline::new(&results, previous.as_ref(), headline_sets(&args.values("set"), &sets), point)
    });
    if let (Some(path), Some(run)) = (&beside_path, &beside) {
        println!("beside: {} ({})", path.display(), run.label);
        if let Some(note) = harmo_bench::report::headline::untied_note(&run.label, run, JudgingPoint::End) {
            println!("{note}");
        }
        headlines.at_end.set_beside(run.label.clone(), run);
    }
    if let Some(previous) = &previous {
        let pieces = results.iter().map(|r| r.id.as_str()).collect();
        let this_run =
            ThisRun { settings: &settings, switches: &switches, params: &params, sets: &sets, pieces };
        let comparison = RunComparison::new(previous, &this_run);
        print_comparison(&previous_path.display().to_string(), previous, &comparison);
        if let Some(note) =
            harmo_bench::report::headline::untied_note(&previous.label, previous, JudgingPoint::End)
        {
            println!("{note}");
        }
        for point in JudgingPoint::ALL {
            headlines.at_mut(point).not_comparable = why_not_comparable(previous, &comparison, point);
        }
    }
    let settled_lag = config.offers.settled_lag;
    let headline = &headlines.at_end;
    if args.has("detail") {
        print_headline(headline);
    } else {
        print_summary(headline);
    }
    let second_check = SecondCheck { at_end: headline, two_bars: &headlines.two_bars, settled_lag };
    second_check.print(args.has("detail"));
    if config.measure_cadences {
        detail::print_cadences(&results, previous.as_ref(), settled_lag);
    }
    if args.has("detail") {
        print_order_share(headline);
        print_published(&pieces, &results, settled_lag)?;
        detail::print_detail(&sets_summary, &results, previous.as_ref(), settled_lag);
        let slices: usize = results.iter().map(|r| r.slices).sum();
        println!("\nanalyzed {} pieces ({slices} slices) in {seconds:.2}s", results.len());
        report::print_timing(&results);
        let named: Vec<String> =
            headline_sets(&args.values("set"), &sets).into_iter().map(|(set, _)| set).collect();
        harmo_bench::search_census::print_census(&results, &named);
    } else {
        println!("\n{DETAIL}");
    }
    let record = RunRecord {
        label: args.value("label").unwrap_or("run").to_string(),
        timestamp: now(),
        seconds,
        settings,
        switches,
        params,
        sets: sets_summary,
        pieces: report::piece_records(&results),
        scored: false,
    };
    let path = PathBuf::from(format!("runs/{}-{}.json", record.timestamp, record.label));
    report::save(&record, &path)?;
    report::save(&record, Path::new("runs/latest.json"))?;
    println!("saved {}", path.display());
    if args.has("judged") {
        crate::judged::print(args, &pieces, (&path.display().to_string(), &record))?;
    }
    if let Some(frames) = args.value("frames") {
        let table = harmo_bench::frame_table::table(&pieces, &record)?;
        std::fs::write(frames, table).map_err(|e| format!("cannot write {frames}: {e}"))?;
        println!("wrote the labels and readings offered at each labelled frame to {frames}");
    }
    Ok(())
}

/// Returns why this run cannot be judged against the previous one at `point`, or nothing where it can.
fn why_not_comparable(previous: &RunRecord, comparison: &RunComparison, point: JudgingPoint) -> Vec<String> {
    match previous.why_not_judged_at(point) {
        Some(why) => vec![why],
        None => comparison.reasons_not_comparable(point),
    }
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
