//! The `probe-*` commands: research measures that read the expert labels, each printing what it finds.

pub mod accounts;
pub mod added_keys;
pub mod cadences;
pub mod chord_grounds;
pub mod drops;
pub mod home_named;
pub mod key_accounts;
pub mod key_play;
pub mod key_signs;
pub mod layer_offers;
pub mod nonchord_tones;
pub mod slices_again;
pub mod stretches;
pub mod texture;

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, load};
use crate::overrides::load_overrides;
use harmo::engine::rule::Rule;
use harmo::engine::ruleset::RuleSet;
use harmo_bench::runner::{BenchPiece, EvalConfig};
use serde::Serialize;

/// What a probe runs on: the pieces of its sets, the rules with their switches, and the settings.
pub struct Setup {
    pub pieces: Vec<BenchPiece>,
    pub rules: RuleSet,
    pub config: EvalConfig,
}

/// Loads the pieces of the sets named with `--set`, or of `default_set`, and the rules of `catalog`
/// with the switches and parameters given on the command line.
pub fn setup(args: &Args, default_set: &str, catalog: Vec<Rule>) -> Result<Setup, String> {
    let sets = expand_sets(&args.values("set"), &[default_set]);
    let rules = RuleSet::new(catalog, &load_overrides(args)?)?;
    let config = eval_config(args)?;
    let pieces = load(args, &sets)?;
    Ok(Setup { pieces, rules, config })
}

/// Prints each record as JSON on a line of its own.
pub fn print_json_lines<T: Serialize>(records: impl IntoIterator<Item = T>) -> Result<(), String> {
    for record in records {
        println!("{}", serde_json::to_string(&record).map_err(|e| e.to_string())?);
    }
    Ok(())
}
