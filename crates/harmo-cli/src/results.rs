//! `harmo results`: runs the standard benchmark and writes RESULTS.md.

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load_with_failures};
use crate::overrides::load_overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::rules::default_rules;
use harmo_bench::judging_point::JudgingPoint;
use harmo_bench::key_changes;
use harmo_bench::offered::common_reading::{CommonReading, by_collection};
use harmo_bench::offered::order::{OrderCounts, Untied};
use harmo_bench::offered::preferred::PreferredCounts;
use harmo_bench::report;
use harmo_bench::report::published::Comparison;
use harmo_bench::results::closure::collections;
use harmo_bench::results::judged;
use harmo_bench::results::markdown::render;
use harmo_bench::results::record::ResultsRecord;
use harmo_bench::runner::{PieceResult, evaluate};
use std::path::Path;
use std::time::Instant;

pub fn run(args: &Args) -> Result<(), String> {
    let started = Instant::now();
    let rules = RuleSet::new(default_rules(), &load_overrides(args)?)?;
    let mut config = eval_config(args)?;
    config.measure_cadences = true;
    let names = |names: &[&str]| names.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let bench_sets = expand_sets(&names(&["test", "agreement", "tune", "agreement-tune"]), &[]);
    let (pieces, failures) = load_with_failures(args, &bench_sets)?;
    for (id, why) in &failures {
        eprintln!("left out {id}: {why}");
    }
    let results = evaluate(&pieces, &rules, &config);
    let sets = report::summarize(&results, &bench_sets).into_iter().filter(|s| s.name != "all").collect();
    let comparison = Comparison::of(&pieces, &results, JudgingPoint::End)?;
    let mut order = OrderCounts::default();
    for result in results.iter().filter(|r| r.sets.iter().any(|s| s == "tune")) {
        let lists = &result.judged.at(JudgingPoint::End).lists;
        order.merge(&OrderCounts::of_lists(lists, &result.thin, Untied::Unordered).ok_or("malformed lists")?);
    }
    let mut preferred = PreferredCounts::default();
    for result in results.iter().filter(|r| r.sets.iter().any(|s| s == "tune")) {
        let counts = result.judged.at(JudgingPoint::End).preferred.as_ref();
        preferred.merge(counts.ok_or("a piece has no counts of the readings preferred")?);
    }
    let judged = judged::load(Path::new(judged::ESTIMATE_PATH));
    // A collection of the test pieces is small, so the test pieces are given pooled, with their counts.
    let closure = [collections(&results, 0, key_changes::report::FEWEST_PIECES), collections(&results, 1, 1)];
    let record = ResultsRecord {
        sets,
        judged,
        order: Some(order),
        preferred: Some(preferred),
        common_reading: common_reading(&results)?,
        comparison,
        closure,
    };
    let path = args.value("out").unwrap_or("RESULTS.md");
    std::fs::write(path, render(&record)?).map_err(|e| format!("{path}: {e}"))?;
    println!("wrote {path} in {:.1}s", started.elapsed().as_secs_f64());
    Ok(())
}

/// Counts where the pieces of `tune` with two analyses list the label that the experts share, by collection.
fn common_reading(results: &[PieceResult]) -> Result<Vec<(&'static str, CommonReading)>, String> {
    let of = |r: &PieceResult| {
        let lists = &r.judged.at(JudgingPoint::End).lists;
        CommonReading::of_lists(lists, Untied::Unordered, &r.paired_frames).ok_or("malformed lists")
    };
    let has_two = |r: &&PieceResult| !r.paired_frames.is_empty() && r.sets.iter().any(|s| s == "tune");
    let counts = results.iter().filter(has_two).map(|r| Ok((r.id.as_str(), of(r)?)));
    let counts = counts.collect::<Result<Vec<_>, String>>()?;
    let pooled = |pieces: Vec<(&str, CommonReading)>| {
        let mut sum = CommonReading::default();
        pieces.iter().for_each(|(_, piece)| sum.merge(piece));
        sum
    };
    Ok(by_collection(&counts).into_iter().map(|(name, pieces)| (name, pooled(pieces))).collect())
}
