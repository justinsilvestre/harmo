//! A set of rules with weights,
//! split by layer and by hook so the engine can call each group directly.

use super::chord::rules::ChordRules;
use super::key::rules::KeyRules;
use super::rule::{Hook, Rule};
use crate::memory::MemoryParams;
use std::collections::HashMap;

/// Rule weights by rule id, and parameter values by `<rule id>.<parameter name>`
/// or `<memory kind id>.<parameter name>`.
pub type Weights = HashMap<String, f32>;

/// A scoring hook with its rule's weight and the values of its rule's parameters.
pub type Scorer<F> = (F, f32, Box<[f64]>);

/// Rules grouped by layer and hook, with weights applied and zero-weight rules left out.
pub struct RuleSet {
    pub rules: Vec<Rule>,
    pub weights: Vec<f32>,
    /// The values of each rule's parameters, in rule order.
    pub params: Vec<Vec<f64>>,
    /// The values of the parameters of each kind of memory.
    pub memory: MemoryParams,
    pub chord: ChordRules,
    pub key: KeyRules,
}

impl RuleSet {
    /// Builds a rule set, overriding default weights by rule id
    /// and default parameter values by `<rule id>.<parameter name>` or `<memory kind id>.<parameter name>`.
    /// Keys in `overrides` that match no rule or parameter are returned as an error, to catch typos.
    pub fn new(rules: Vec<Rule>, overrides: &Weights) -> Result<RuleSet, String> {
        let mut weights: Vec<f32> = rules.iter().map(|r| r.default_weight).collect();
        let mut params: Vec<Vec<f64>> = rules.iter().map(Rule::default_params).collect();
        let mut memory = MemoryParams::default();
        for (key, &value) in overrides {
            if let Some(index) = rules.iter().position(|r| r.id == key.as_str()) {
                weights[index] = value;
            } else if let Some((index, param)) = find_param(&rules, key) {
                params[index][param] = f64::from(value);
            } else if !memory.set(key, f64::from(value)) {
                return Err(format!("unknown rule id or parameter in weights: {key}"));
            }
        }
        let (chord, key) = hooks_of(&rules, &weights, &params, true);
        Ok(RuleSet { rules, weights, params, memory, chord, key })
    }

    /// Returns the rule set without its scores, for the search that holds a listener state, in which no score
    /// decides anything (docs/design/listener-state.md, "What the model leaves to score"): the hooks that only
    /// score are left out, and so are those that only keep a rival or a candidate from a score cut, which that
    /// search never makes. A rival bass costs nothing. Every other hook stays, switched on or off by its rule's
    /// weight as before.
    pub fn unscored(&self) -> RuleSet {
        let (chord, key) = hooks_of(&self.rules, &self.weights, &self.params, false);
        RuleSet {
            rules: self.rules.clone(),
            weights: self.weights.clone(),
            params: self.params.clone(),
            memory: self.memory.clone(),
            chord,
            key,
        }
    }

    pub fn weight_of(&self, id: &str) -> Option<f32> {
        self.rules.iter().position(|r| r.id == id).map(|i| self.weights[i])
    }

    /// Returns the values of a rule's parameters, given the rule's id, or its defaults where the set lacks it.
    pub fn params_of(&self, rule: &Rule) -> Vec<f64> {
        let index = self.rules.iter().position(|r| r.id == rule.id);
        index.map_or_else(|| rule.default_params(), |i| self.params[i].clone())
    }

    /// Returns the value of a rule's parameter, given the rule's id and the parameter's name.
    pub fn param_of(&self, id: &str, name: &str) -> Option<f64> {
        let (index, param) = find_param(&self.rules, &format!("{id}.{name}"))?;
        Some(self.params[index][param])
    }

    /// Returns every parameter value that differs from its default,
    /// keyed by `<rule id>.<name>` or `<memory kind id>.<name>`.
    pub fn overridden_params(&self) -> Vec<(String, f64)> {
        let rules = self.rules.iter().zip(&self.params);
        let changed = |(rule, values): (&Rule, &Vec<f64>)| {
            let pairs = rule.params.iter().zip(values.iter());
            pairs
                .filter(|(p, v)| p.default != **v)
                .map(|(p, v)| (format!("{}.{}", rule.id, p.name), *v))
                .collect::<Vec<_>>()
        };
        rules.flat_map(changed).chain(self.memory.overridden()).collect()
    }
}

/// Groups the hooks of the rules with a weight other than zero by layer and kind, each with its weight, or, where
/// not `scored`, without the hooks that only score or serve a score cut and with a weight of zero on the others.
fn hooks_of(rules: &[Rule], weights: &[f32], params: &[Vec<f64>], scored: bool) -> (ChordRules, KeyRules) {
    let (mut chord, mut key) = (ChordRules::default(), KeyRules::default());
    for (index, ((rule, &weight), params)) in rules.iter().zip(weights).zip(params).enumerate() {
        let kept =
            |hook: &&Hook| weight != 0.0 && (scored || !hook.only_scores() && !hook.serves_score_cut());
        let cost = if scored { weight } else { 0.0 };
        for hook in rule.hooks.iter().filter(kept) {
            let params: Box<[f64]> = params.clone().into_boxed_slice();
            match *hook {
                Hook::Chord(hook) => chord.add((hook, rule.id), cost, params),
                Hook::Key(hook) => key.add(hook, (cost, index), params),
            }
        }
    }
    chord.unscored = !scored;
    (chord, key)
}

/// Finds the rule and parameter that a key `<rule id>.<parameter name>` names, as their indices.
fn find_param(rules: &[Rule], key: &str) -> Option<(usize, usize)> {
    let (id, name) = key.rsplit_once('.')?;
    let index = rules.iter().position(|r| r.id == id)?;
    let param = rules[index].params.iter().position(|p| p.name == name)?;
    Some((index, param))
}
