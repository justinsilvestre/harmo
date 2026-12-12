//! Reads the rule weights and parameter values that the command line overrides.

use crate::args::Args;
use harmo::engine::ruleset::Weights;
use harmo::engine::search::listener::RULE_OVERRIDES;
use harmo_bench::settings::is_setting;

/// Reads the rule weights and parameter values that `--weights FILE` and `--params FILE` give,
/// leaving out the settings they name, which `config::eval_config` reads.
/// With the listener-state search switched on, it also sets the rules that search changes, unless they are given.
pub fn load_overrides(args: &Args) -> Result<Weights, String> {
    let mut overrides = load_files(args)?;
    overrides.retain(|name, _| !is_setting(name));
    if crate::config::eval_config(args)?.offers.engine.listener_state {
        for &(name, value) in RULE_OVERRIDES {
            overrides.entry(name.to_string()).or_insert(value);
        }
    }
    Ok(overrides)
}

/// Reads `--weights FILE` and `--params FILE`, each a JSON object of rule ids (for weights),
/// `<rule id>.<parameter name>` keys (for parameters) and setting names, into one set of overrides.
/// Either file may hold any kind of key; where both files set a key, `--params` wins.
pub fn load_files(args: &Args) -> Result<Weights, String> {
    let mut overrides = load_file(args.value("weights"))?;
    overrides.extend(load_file(args.value("params"))?);
    Ok(overrides)
}

fn load_file(path: Option<&str>) -> Result<Weights, String> {
    let Some(path) = path else {
        return Ok(Weights::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}
