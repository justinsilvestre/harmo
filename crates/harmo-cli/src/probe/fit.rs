//! `harmo probe-fit`: compares the score of the path the engine prefers with that of the expert's path,
//! found by adding the oracle at a large weight.

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load};
use crate::overrides::load_overrides;
use crate::probe::print_json_lines;
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::rules::default_rules;
use harmo_probes::fit_totals::{FitRules, probe};

/// How much the oracle adds for each slice read as the expert reads it, when `probe-fit` finds the expert's path.
const FIT_ORACLE_WEIGHT: f64 = 100.0;

pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["tune"]);
    let overrides = load_overrides(args)?;
    let base = RuleSet::new(default_rules(), &overrides)?;
    let weight = args.number("oracle-weight")?.unwrap_or(FIT_ORACLE_WEIGHT) as f32;
    let constrained = with_full_oracle(&overrides, weight)?;
    let cost = args.number("cost")?.map(|cost| with_full_oracle(&overrides, -cost as f32)).transpose()?;
    let config = eval_config(args)?;
    let pieces = load(args, &sets)?;
    let top = cost.as_ref().unwrap_or(&base);
    let rules = FitRules { base: &base, top, constrained: &constrained };
    print_json_lines(probe(&pieces, rules, &config, args.has("regions")))
}

/// Returns the rules with the oracle's `full` mode added at `weight` for each slice read as the expert reads it.
fn with_full_oracle(overrides: &Weights, weight: f32) -> Result<RuleSet, String> {
    let mut catalog = default_rules();
    catalog.extend_from_slice(harmo_probes::oracle::rules_for("full"));
    let mut with_oracle = overrides.clone();
    with_oracle.insert("probe.oracle_cadence".to_string(), weight);
    RuleSet::new(catalog, &with_oracle)
}
