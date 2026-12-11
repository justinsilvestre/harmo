//! A round 12 probe, off by default: pruning that leaves out the charges for a change of key
//! until the change has lasted a while, so that a hypothesis that changed key lately is compared
//! with one that has not changed yet as if neither had paid. Only pruning sees the difference:
//! stored scores, the ranking at the end and every reported score keep the charges.

use crate::engine::key::contexts::KeyDepartureContext;
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};

/// Which charges for a change of key pruning defers, and for how long.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeferredCharge {
    /// How long after a change of key its charges stay out of pruning, in quarter notes. Zero turns it off.
    pub horizon: f64,
    /// Whether the departure rules' charges (leaving a brief, unconfirmed or tonicless area)
    /// are deferred along with `key.modulation`.
    pub departures: bool,
}

/// Returns, for each pending hypothesis, the weighted score (zero or less) that the charges for its
/// changes of key within the horizon before the moment's slice contributed: what pruning takes back out.
pub fn deferred_charges(
    pending: &Pending,
    moment: &Moment,
    rules: &RuleSet,
    defer: DeferredCharge,
) -> Vec<f32> {
    let modulation = rules.weight_of("key.modulation").unwrap_or(0.0);
    let charge = |h: &PendingKeyHypothesis| recent_charges(pending, h, moment, rules, (modulation, defer));
    pending.key.hypotheses.iter().map(charge).collect()
}

/// Walks back through a hypothesis's segments that began within the horizon,
/// adding up the charges of each change of key between them.
fn recent_charges(
    pending: &Pending,
    hypothesis: &PendingKeyHypothesis,
    moment: &Moment,
    rules: &RuleSet,
    (modulation, defer): (f32, DeferredCharge),
) -> f32 {
    let now = moment.slice().start;
    let segment = pending.segment(hypothesis);
    let (mut key, mut start) = (segment.function.key, segment.heard.start as usize);
    let mut previous = hypothesis.previous;
    let mut total = 0.0;
    while previous != KeyHypothesisId::NONE && now - moment.slices[start].start < defer.horizon {
        let left = moment.layers.segment(previous);
        if left.function.key != key {
            total += departures(moment, previous, start, rules, defer) - modulation;
        }
        (key, start) = (left.function.key, left.heard.start as usize);
        previous = moment.layers.key.get(previous).previous;
    }
    total
}

/// The departure rules' charges for leaving the last segment of `left` at the slice `at`, if deferred.
fn departures(
    moment: &Moment,
    left: KeyHypothesisId,
    at: usize,
    rules: &RuleSet,
    defer: DeferredCharge,
) -> f32 {
    if !defer.departures {
        return 0.0;
    }
    let previous = moment.layers.segment(left);
    let context = KeyDepartureContext::new(&previous, &moment.slices[at], moment.history(left));
    rules.key.score_departures(&context).iter().sum()
}
