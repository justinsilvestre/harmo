//! Reads the rule switches and parameter values that the command line overrides.

use crate::args::Args;
use harmo::engine::ruleset::Overrides;
use harmo_bench::settings::is_setting;

/// Reads the rule switches and parameter values that `--params FILE` gives,
/// leaving out the settings it names, which `config::eval_config` reads.
pub fn load_overrides(args: &Args) -> Result<Overrides, String> {
    let mut overrides = load_files(args)?;
    overrides.retain(|name, _| !is_setting(name));
    Ok(overrides)
}

/// Reads `--params FILE`, a JSON object of rule ids (0 switches a rule off, any other value on),
/// `<rule id>.<parameter name>` keys (for parameters) and setting names, into one set of overrides.
pub fn load_files(args: &Args) -> Result<Overrides, String> {
    let Some(path) = args.value("params") else {
        return Ok(Overrides::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}
