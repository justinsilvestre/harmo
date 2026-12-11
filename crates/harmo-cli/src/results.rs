//! `harmo results`: runs the standard benchmark, lists the differences from the experts, and writes RESULTS.md.

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load_with_failures};
use crate::overrides::load_overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::rules::default_rules;
use harmo_bench::closure;
use harmo_bench::differences::summary::{find_differences, summarize};
use harmo_bench::report;
use harmo_bench::results::judged;
use harmo_bench::results::markdown::render;
use harmo_bench::results::record::ResultsRecord;
use harmo_bench::runner::{EvalConfig, evaluate};
use std::path::Path;
use std::time::Instant;

pub fn run(args: &Args) -> Result<(), String> {
    let started = Instant::now();
    let rules = RuleSet::new(default_rules(), &load_overrides(args)?)?;
    let config = EvalConfig { measure_cadences: true, ..eval_config(args)? };
    let names = |names: &[&str]| names.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let bench_sets = expand_sets(&names(&["test", "agreement", "tune", "agreement-tune"]), &[]);
    let compared_sets = expand_sets(&names(&["tune", "agreement-tune"]), &[]);
    let (pieces, failures) = load_with_failures(args, &bench_sets)?;
    for (id, why) in &failures {
        eprintln!("left out {id}: {why}");
    }
    let results = evaluate(&pieces, &rules, &config);
    let sets = report::summarize(&results, &bench_sets).into_iter().filter(|s| s.name != "all").collect();
    let closure = closure::intervals::closure_tables(&results);
    let compared: Vec<_> =
        pieces.into_iter().filter(|p| p.sets.iter().any(|s| compared_sets.contains(s))).collect();
    let differences = summarize(&find_differences(&compared, &rules, &config), &compared_sets);
    let record =
        ResultsRecord { sets, differences, closure, judged: judged::load(Path::new(judged::ESTIMATE_PATH)) };
    let path = args.value("out").unwrap_or("RESULTS.md");
    std::fs::write(path, render(&record)?).map_err(|e| format!("{path}: {e}"))?;
    println!("wrote {path} in {:.1}s", started.elapsed().as_secs_f64());
    Ok(())
}
