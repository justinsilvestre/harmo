//! Sweeps: evaluate many settings of rule switches, parameters and search settings on pieces that are loaded only
//! once.

use super::practical::ACCEPTABLE;
use super::report::{SetRecord, summarize};
use super::runner::{BenchPiece, EvalConfig, evaluate};
use super::settings::apply_settings;
use harmo::engine::rule::Rule;
use harmo::engine::ruleset::{Overrides, RuleSet};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A sweep definition, read from JSON.
#[derive(Clone, Debug, Deserialize)]
pub struct SweepSpec {
    /// Benchmark sets to load.
    pub sets: Vec<String>,
    /// The set and the figure used to rank settings, one of `OBJECTIVES`. Older sweeps call the figure
    /// `objective_feature`.
    pub objective_set: String,
    #[serde(alias = "objective_feature")]
    pub objective: String,
    /// Rule switches, parameter values and settings shared by every point of the sweep.
    #[serde(default)]
    pub base: BTreeMap<String, f32>,
    /// Values to try for each rule id, rule parameter or setting.
    pub grid: BTreeMap<String, Vec<f32>>,
    /// Varies one rule at a time from the base instead of trying every combination.
    #[serde(default)]
    pub one_at_a_time: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct SweepResult {
    pub overrides: BTreeMap<String, f32>,
    pub objective: f64,
    pub sets: Vec<SetRecord>,
}

/// The figures a sweep can rank settings by, each a share of the music on the objective set:
/// where a reading offered at the end of the piece is acceptable (right, written differently or defensible), the first figure that
/// decides whether a change is kept. The reading ranked first never decides a change, so no sweep ranks settings by it.
pub const OBJECTIVES: [&str; 1] = ["acceptable offered"];

pub fn settings(spec: &SweepSpec) -> Vec<BTreeMap<String, f32>> {
    if spec.one_at_a_time {
        let variations = spec.grid.iter().flat_map(|(id, values)| values.iter().map(move |v| (id, *v)));
        let vary = |(id, value): (&String, f32)| {
            let mut overrides = spec.base.clone();
            overrides.insert(id.clone(), value);
            overrides
        };
        return std::iter::once(spec.base.clone()).chain(variations.map(vary)).collect();
    }
    let mut combinations = vec![spec.base.clone()];
    for (id, values) in &spec.grid {
        let mut extended = Vec::with_capacity(combinations.len() * values.len());
        for combination in &combinations {
            for value in values {
                let mut setting = combination.clone();
                setting.insert(id.clone(), *value);
                extended.push(setting);
            }
        }
        combinations = extended;
    }
    combinations
}

/// Runs every setting and returns the results, best objective first.
/// `on_result` is called after each setting, so progress can be shown during long sweeps.
pub fn run_sweep(
    spec: &SweepSpec,
    rules: &[Rule],
    pieces: &[BenchPiece],
    config: &EvalConfig,
    on_result: &mut dyn FnMut(usize, usize, &SweepResult),
) -> Result<Vec<SweepResult>, String> {
    let all = settings(spec);
    let mut results = Vec::with_capacity(all.len());
    for (index, setting) in all.iter().enumerate() {
        let overrides: Overrides = setting.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let (config, overrides) = apply_settings(config, &overrides);
        let ruleset = RuleSet::new(rules.to_vec(), &overrides)?;
        let sets = summarize(&evaluate(pieces, &ruleset, &config), &spec.sets);
        let objective = objective(&sets, spec)?;
        let result = SweepResult { overrides: setting.clone(), objective, sets };
        on_result(index + 1, all.len(), &result);
        results.push(result);
    }
    results.sort_by(|a, b| b.objective.total_cmp(&a.objective));
    Ok(results)
}

fn objective(sets: &[SetRecord], spec: &SweepSpec) -> Result<f64, String> {
    let set = sets.iter().find(|s| s.name == spec.objective_set);
    let set = set.ok_or_else(|| format!("objective set {} has no pieces", spec.objective_set))?;
    let categories = match spec.objective.as_str() {
        "acceptable offered" => set.judged.at_end.as_ref().map(|judged| judged.counts.best.whole),
        other => return Err(format!("unknown objective {other}; use one of {}", OBJECTIVES.join(", "))),
    };
    let categories = categories.ok_or_else(|| format!("{} has no verdicts", set.name))?;
    let total: u64 = categories.iter().sum();
    Ok(categories[..ACCEPTABLE].iter().sum::<u64>() as f64 / total.max(1) as f64)
}
