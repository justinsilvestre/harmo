//! Explains why one hypothesis scores above another, rule by rule.

use crate::engine::model::KeyHypothesisId;
use crate::engine::path::segments_of;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Analysis;
use crate::engine::trace::trace_segment;
use crate::score::slicing::Slice;
use serde::Serialize;

/// One rule's share of the difference between two hypotheses' scores.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RuleDifference {
    pub rule: &'static str,
    /// The rule's weighted score along the first hypothesis minus that along the second:
    /// positive when the rule favours the first.
    pub amount: f32,
}

/// Returns each rule's weighted score along `first` minus that along `second`,
/// over the segments the two do not share, largest difference first, leaving out rules that do not differ.
/// The close hooks of each hypothesis's last segment are left out,
/// since a hypothesis's score does not yet include them.
/// Also returns where the two hypotheses part: the start of their first segment that differs.
pub fn trace_difference(
    analysis: &Analysis,
    slices: &[Slice],
    rules: &RuleSet,
    (first, second): (KeyHypothesisId, KeyHypothesisId),
) -> (Vec<RuleDifference>, Option<f64>) {
    let paths = [segments_of(analysis, slices, first), segments_of(analysis, slices, second)];
    let shared = paths[0].iter().zip(&paths[1]).take_while(|(a, b)| a.hypothesis == b.hypothesis).count();
    let mut differences: Vec<RuleDifference> = Vec::new();
    for (path, sign) in paths.iter().zip([1.0, -1.0]) {
        for (index, segment) in path.iter().enumerate().skip(shared) {
            let is_last = index + 1 == path.len();
            let contributions = trace_segment(analysis, slices, rules, segment);
            for c in contributions.iter().filter(|c| !(is_last && c.hook.ends_with("_close"))) {
                add(&mut differences, c.rule, sign * c.weighted);
            }
        }
    }
    differences.retain(|d| d.amount.abs() >= 0.005);
    differences.sort_by(|a, b| b.amount.abs().total_cmp(&a.amount.abs()));
    (differences, paths[0].get(shared).map(|segment| segment.start))
}

fn add(differences: &mut Vec<RuleDifference>, rule: &'static str, amount: f32) {
    match differences.iter_mut().find(|d| d.rule == rule) {
        Some(difference) => difference.amount += amount,
        None => differences.push(RuleDifference { rule, amount }),
    }
}
