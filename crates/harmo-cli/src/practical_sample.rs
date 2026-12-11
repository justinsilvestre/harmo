//! `harmo practical-sample`: draws moments for a judge from each group of practical verdicts and prints them as JSON,
//! or with `--at` prints the verdicts at the moments that a file lists as {name, piece, time}.

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load};
use crate::overrides::load_overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::rules::default_rules;
use harmo_bench::practical::sample::{Draw, Moment, places_at, sample};

pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["tune"]);
    let rules = RuleSet::new(default_rules(), &load_overrides(args)?)?;
    let (pieces, config) = (load(args, &sets)?, eval_config(args)?);
    let places = match args.value("at") {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let moments: Vec<Moment> = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
            places_at(&pieces, &rules, &config, &moments)
        }
        None => {
            let count = args.number("count")?.unwrap_or(16.0) as usize;
            let seed = args.number("seed")?.unwrap_or(1.0) as u64;
            let draw = match (args.has("trials"), args.has("alternatives")) {
                (true, _) => Draw::Trials,
                (_, true) => Draw::Alternatives,
                _ => Draw::Verdicts,
            };
            sample(&pieces, &rules, &config, (draw, count, seed), args.value("only"))
        }
    };
    println!("{}", serde_json::to_string_pretty(&places).map_err(|e| e.to_string())?);
    Ok(())
}
