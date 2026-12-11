//! `harmo sweep`: evaluates the weight settings that a sweep file lists, and saves them best first.

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load, now};
use crate::usage::USAGE;
use harmo::rules::default_rules;
use harmo_bench::sweep::{SweepResult, SweepSpec, run_sweep};
use std::path::PathBuf;
use std::time::Instant;

pub fn run(args: &Args) -> Result<(), String> {
    let spec_path = args.positional(0).ok_or(USAGE)?;
    let text = std::fs::read_to_string(spec_path).map_err(|e| format!("{spec_path}: {e}"))?;
    let mut spec: SweepSpec = serde_json::from_str(&text).map_err(|e| format!("{spec_path}: {e}"))?;
    spec.sets = expand_sets(&spec.sets, &[]);
    let config = eval_config(args)?;
    let pieces = load(args, &spec.sets)?;
    let started = Instant::now();
    let mut progress = |done: usize, total: usize, result: &SweepResult| {
        let elapsed = started.elapsed().as_secs_f64();
        println!("[{done}/{total} {elapsed:.1}s] objective {:.4}  {:?}", result.objective, result.weights);
    };
    let results = run_sweep(&spec, &default_rules(), &pieces, &config, &mut progress)?;
    println!("\nbest settings:");
    for result in results.iter().take(10) {
        println!("{:.4}  {:?}", result.objective, result.weights);
    }
    let path = PathBuf::from(format!("runs/sweep-{}.json", now()));
    let text = serde_json::to_string_pretty(&results).map_err(|e| e.to_string())?;
    std::fs::create_dir_all("runs").map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    println!("saved {}", path.display());
    Ok(())
}
