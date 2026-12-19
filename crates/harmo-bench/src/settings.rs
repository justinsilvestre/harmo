//! The settings of a bench run by name: those of the search and the offers, and those of the judging.
//! Runs record them, so that two runs can be told comparable or not, and override files and sweeps set them
//! beside the rule switches.

use super::equivalence::{Credit, EQUIVALENCES};
use super::report::VERDICT_SCHEME;
use super::runner::EvalConfig;
use harmo::engine::ruleset::Overrides;
use harmo::engine::setting::Setting;
use harmo::offers::settings as offers;
use std::collections::BTreeMap;

/// The settings of how the readings offered are judged.
pub const JUDGING_SETTINGS: &[Setting<EvalConfig>] = &[
    Setting { name: "timing_tolerance", get: |c| c.timing_tolerance, set: |c, v| c.timing_tolerance = v },
    Setting { name: "detail_limit", get: |c| c.detail_limit, set: |c, v| c.detail_limit = v },
    Setting { name: "pivot_limit", get: |c| c.pivot_limit, set: |c, v| c.pivot_limit = v },
];

/// Returns the name of every setting, those of the search and the offers first.
pub fn setting_names() -> impl Iterator<Item = &'static str> {
    offers::setting_names().chain(JUDGING_SETTINGS.iter().map(|setting| setting.name))
}

/// Reports whether a name is a setting's rather than a rule's or a parameter's.
pub fn is_setting(name: &str) -> bool {
    setting_names().any(|setting| setting == name)
}

/// Sets the setting that `name` names, and reports whether there is one.
pub fn set_setting(config: &mut EvalConfig, name: &str, value: f64) -> bool {
    if offers::set_setting(&mut config.offers, name, value) {
        return true;
    }
    let judging = JUDGING_SETTINGS.iter().find(|setting| setting.name == name);
    judging.map(|setting| (setting.set)(config, value)).is_some()
}

/// Splits overrides into the settings they name, applied to a copy of `config`, and the rest:
/// the rule switches and parameters.
pub fn apply_settings(config: &EvalConfig, overrides: &Overrides) -> (EvalConfig, Overrides) {
    let mut config = config.clone();
    let mut rest = Overrides::new();
    let mut ordered: Vec<(&String, &f32)> = overrides.iter().collect();
    ordered.sort_by_key(|(name, _)| name.as_str());
    for (name, &value) in ordered {
        if !set_setting(&mut config, name, f64::from(value)) {
            rest.insert(name.clone(), value);
        }
    }
    (config, rest)
}

/// Returns every setting with its value, the scheme of verdicts the run is judged by,
/// and each equivalence left out as a setting with the value 1.
pub fn settings_of(config: &EvalConfig) -> BTreeMap<String, f64> {
    let judging = JUDGING_SETTINGS.iter().map(|setting| (setting.name, (setting.get)(config)));
    let scheme = std::iter::once(("verdict_scheme", VERDICT_SCHEME));
    let named = offers::settings_of(&config.offers)
        .chain(judging)
        .chain(scheme)
        .map(|(name, value)| (name.to_string(), value));
    named.chain(without_equivalences(config)).collect()
}

/// Names the equivalences switched off, as settings with the value 1.
fn without_equivalences(config: &EvalConfig) -> impl Iterator<Item = (String, f64)> + '_ {
    let is_off = |e: &Credit| !config.equivalences.contains(*e);
    EQUIVALENCES.into_iter().filter(is_off).map(|e| (format!("without_equivalence_{}", e.name()), 1.0))
}
