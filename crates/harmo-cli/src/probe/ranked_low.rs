//! `harmo probe-ranked-low`: the expert readings that the engine holds but ranks low,
//! and with `--contrast`, how a trial's weights (`--form FILE`) would rank them.

use super::{Setup, catalog_with_oracle, print_json_lines, setup};
use crate::args::Args;
use crate::overrides::load_overrides;
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::rules::default_rules;
use harmo_probes::ranked_low;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", catalog_with_oracle(args))?;
    if args.has("contrast") {
        let form = match args.value("form") {
            Some(path) => {
                let mut overrides = load_overrides(args)?;
                overrides.extend(form_overrides(path)?);
                Some(RuleSet::new(default_rules(), &overrides)?)
            }
            None => None,
        };
        return print_json_lines(ranked_low::contrast::probe(&pieces, &rules, form.as_ref(), &config));
    }
    print_json_lines(ranked_low::probe(&pieces, &rules, &config))
}

/// Reads a trial's weights and parameters, one JSON object of rule ids and parameter keys, on top of
/// those of `--weights` and `--params`.
fn form_overrides(path: &str) -> Result<Weights, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}
