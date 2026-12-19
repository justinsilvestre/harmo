//! A set of rules, each switched on or off,
//! split by layer and by hook so the engine can call each group directly.

use super::chord::rules::ChordRules;
use super::key::rules::KeyRules;
use super::rule::{Hook, Rule};
use crate::memory::MemoryParams;
use std::collections::HashMap;

/// Rule switches by rule id (0 switches a rule off, any other value on), and parameter values by
/// `<rule id>.<parameter name>` or `<memory kind id>.<parameter name>`.
pub type Overrides = HashMap<String, f32>;

/// Rules grouped by layer and hook, with the rules switched off left out.
pub struct RuleSet {
    pub rules: Vec<Rule>,
    /// Whether each rule is on, in rule order.
    pub on: Vec<bool>,
    /// The values of each rule's parameters, in rule order.
    pub params: Vec<Vec<f64>>,
    /// The values of the parameters of each kind of memory.
    pub memory: MemoryParams,
    pub chord: ChordRules,
    pub key: KeyRules,
}

impl RuleSet {
    /// Builds a rule set with every rule on, switching rules off by rule id
    /// and overriding default parameter values by `<rule id>.<parameter name>` or `<memory kind id>.<parameter name>`.
    /// Keys in `overrides` that match no rule or parameter are returned as an error, to catch typos.
    pub fn new(rules: Vec<Rule>, overrides: &Overrides) -> Result<RuleSet, String> {
        let mut on: Vec<bool> = vec![true; rules.len()];
        let mut params: Vec<Vec<f64>> = rules.iter().map(Rule::default_params).collect();
        let mut memory = MemoryParams::default();
        for (key, &value) in overrides {
            if let Some(index) = rules.iter().position(|r| r.id == key.as_str()) {
                on[index] = value != 0.0;
            } else if let Some((index, param)) = find_param(&rules, key) {
                params[index][param] = f64::from(value);
            } else if !memory.set(key, f64::from(value)) {
                return Err(format!("unknown rule id or parameter in overrides: {key}"));
            }
        }
        let (chord, key) = hooks_of(&rules, &on, &params);
        Ok(RuleSet { rules, on, params, memory, chord, key })
    }

    /// Returns each rule that is on, with the values of its parameters, in rule order.
    pub fn rules_on(&self) -> impl Iterator<Item = (&Rule, &Vec<f64>)> {
        let all = self.rules.iter().zip(&self.params).zip(&self.on);
        all.filter(|(_, on)| **on).map(|(rule, _)| rule)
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

/// Groups the hooks of the rules that are on by layer and kind.
fn hooks_of(rules: &[Rule], on: &[bool], params: &[Vec<f64>]) -> (ChordRules, KeyRules) {
    let (mut chord, mut key) = (ChordRules::default(), KeyRules::default());
    for ((rule, &on), params) in rules.iter().zip(on).zip(params) {
        for hook in rule.hooks.iter().filter(|_| on) {
            let params: Box<[f64]> = params.clone().into_boxed_slice();
            match *hook {
                Hook::Chord(hook) => chord.add((hook, rule.id), params),
                Hook::Key(hook) => key.add(hook, params),
            }
        }
    }
    (chord, key)
}

/// Finds the rule and parameter that a key `<rule id>.<parameter name>` names, as their indices.
fn find_param(rules: &[Rule], key: &str) -> Option<(usize, usize)> {
    let (id, name) = key.rsplit_once('.')?;
    let index = rules.iter().position(|r| r.id == id)?;
    let param = rules[index].params.iter().position(|p| p.name == name)?;
    Some((index, param))
}
