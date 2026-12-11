//! Explains why a new segment opened after one hypothesis rather than another, rule by rule.
//!
//! A new reading opens only after the hypothesis that leads into it best: the one whose score, with the close
//! rules of its last segment and the transition and departure rules of moving to the reading, is highest.
//! A hypothesis's score does not yet include the close rules of its last segment, so the shares of the gap
//! between two hypotheses leave those rules out; the shares of the gap between their lead-ins count them.

use crate::engine::model::KeyHypothesisId;
use crate::engine::path::segments_of;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Analysis;
use crate::engine::trace::difference::RuleDifference;
use crate::engine::trace::{Contribution, trace_opening, trace_segment};
use crate::score::slicing::Slice;

/// Returns each rule's share of the lead-in into the reading that `opened` begins of the hypothesis it opened
/// after (its parent) minus that of `other`, a hypothesis held on the slice before, largest share first,
/// leaving out rules that do not differ. Each share counts the rule over the segments the two do not share,
/// the close rules of each one's last segment included, and in the move from each to the new reading.
pub fn trace_lead_in_difference(
    analysis: &Analysis,
    slices: &[Slice],
    rules: &RuleSet,
    (opened, other): (KeyHypothesisId, KeyHypothesisId),
) -> Vec<RuleDifference> {
    let parent = analysis.layers.key.get(opened).previous;
    let paths = [segments_of(analysis, slices, parent), segments_of(analysis, slices, other)];
    let shared = paths[0].iter().zip(&paths[1]).take_while(|(a, b)| a.hypothesis == b.hypothesis).count();
    let span = segments_of(analysis, slices, opened).last().map_or((0, 0), |segment| segment.slices);
    let mut differences: Vec<RuleDifference> = Vec::new();
    for ((path, sign), after) in paths.iter().zip([1.0, -1.0]).zip([parent, other]) {
        let own =
            path.iter().skip(shared).flat_map(|segment| trace_segment(analysis, slices, rules, segment));
        let opening = trace_opening(&analysis.layers, (slices, span), rules, (after, opened));
        for contribution in own.chain(opening) {
            add(&mut differences, &contribution, sign);
        }
    }
    differences.retain(|d| d.amount.abs() >= 0.005);
    differences.sort_by(|a, b| b.amount.abs().total_cmp(&a.amount.abs()));
    differences
}

fn add(differences: &mut Vec<RuleDifference>, contribution: &Contribution, sign: f32) {
    let amount = sign * contribution.weighted;
    match differences.iter_mut().find(|d| d.rule == contribution.rule) {
        Some(difference) => difference.amount += amount,
        None => differences.push(RuleDifference { rule: contribution.rule, amount }),
    }
}
