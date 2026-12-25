//! `harmo results`: runs the standard benchmark and writes RESULTS.md.

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load_with_failures};
use crate::overrides::load_overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::rules::default_rules;
use harmo_bench::judging_point::JudgingPoint;
use harmo_bench::offered::order::{OrderCounts, Untied};
use harmo_bench::report;
use harmo_bench::report::published::Comparison;
use harmo_bench::results::judged;
use harmo_bench::results::markdown::render;
use harmo_bench::results::record::ResultsRecord;
use harmo_bench::runner::evaluate;
use std::path::Path;
use std::time::Instant;

pub fn run(args: &Args) -> Result<(), String> {
    let started = Instant::now();
    let rules = RuleSet::new(default_rules(), &load_overrides(args)?)?;
    let config = eval_config(args)?;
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
    let judged = judged::load(Path::new(judged::ESTIMATE_PATH));
    let record = ResultsRecord { sets, judged, order: Some(order), comparison };
    let path = args.value("out").unwrap_or("RESULTS.md");
    std::fs::write(path, render(&record)?).map_err(|e| format!("{path}: {e}"))?;
    println!("wrote {path} in {:.1}s", started.elapsed().as_secs_f64());
    Ok(())
}
