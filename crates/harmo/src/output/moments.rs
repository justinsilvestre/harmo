//! The moments of the analysis document: the reading that the listener held after each slice,
//! given as its changes from the reading held after the slice before.

use super::analysis::{ReadingOutput, reading_output};
use crate::engine::path::SegmentReading;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Analysis;
use crate::engine::trace::Contribution;
use crate::heard::Heard;
use crate::score::slicing::Slice;
use serde::Serialize;

/// The reading held after one slice: the segments of the best hypothesis of the beam,
/// from the first that the reading held after the slice before does not have.
/// The earlier segments are those of that reading which begin before the first one listed.
#[derive(Serialize)]
pub struct MomentOutput {
    pub segments: Vec<HeldSegmentOutput>,
}

/// A segment of the reading held at a moment.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct HeldSegmentOutput {
    pub start: f64,
    pub end: f64,
    pub reading: ReadingOutput,
    /// Each rule's share of the segment's score as the listener held it when the moment listed it.
    /// Rules whose share is zero are left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace: Option<Vec<RuleShareOutput>>,
}

/// One rule's contribution to a reading's score, summed over the rule's hooks.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct RuleShareOutput {
    pub rule: &'static str,
    pub weighted: f32,
}

/// What describing the moments needs besides the analysis.
pub struct MomentContext<'a> {
    pub slices: &'a [Slice],
    pub rules: &'a RuleSet,
}

/// Describes the reading held after each slice, in order.
pub fn moments_output(analysis: &Analysis, context: &MomentContext) -> Vec<MomentOutput> {
    let mut held: Vec<SegmentReading> = Vec::new();
    let moments = Heard::moments(analysis, context.slices, 0.0);
    moments.map(|heard| moment_output(&heard, context.rules, &mut held)).collect()
}

/// Describes the reading held after the slice heard now, given the reading held after the slice before,
/// which it then replaces.
fn moment_output(heard: &Heard, rules: &RuleSet, held: &mut Vec<SegmentReading>) -> MomentOutput {
    let segments = heard.held_reading();
    let kept = shared_segments(held, &segments);
    let listed = segments[kept..].iter().map(|segment| traced_held_segment(heard, rules, segment));
    let moment = MomentOutput { segments: listed.collect() };
    *held = segments;
    moment
}

/// Describes a held segment with its trace as it stands in the hypothesis that holds it.
fn traced_held_segment(heard: &Heard, rules: &RuleSet, segment: &SegmentReading) -> HeldSegmentOutput {
    let trace = shares_by_rule(&heard.trace(rules, segment));
    HeldSegmentOutput { trace: Some(trace), ..held_segment(segment) }
}

/// Sums a trace's contributions by rule, in the order of each rule's first contribution,
/// and leaves out the rules whose share is zero.
pub fn shares_by_rule(trace: &[Contribution]) -> Vec<RuleShareOutput> {
    let mut shares: Vec<RuleShareOutput> = Vec::new();
    for contribution in trace {
        match shares.iter_mut().find(|share| share.rule == contribution.rule) {
            Some(share) => share.weighted += contribution.weighted,
            None => shares.push(RuleShareOutput { rule: contribution.rule, weighted: contribution.weighted }),
        }
    }
    shares.retain(|share| share.weighted != 0.0);
    shares
}

/// Counts the leading segments of `current` that `previous` has with the same start, end and reading.
fn shared_segments(previous: &[SegmentReading], current: &[SegmentReading]) -> usize {
    let is_same = |(a, b): &(&SegmentReading, &SegmentReading)| {
        a.start == b.start
            && a.end == b.end
            && a.label == b.label
            && a.reading.function.category == b.reading.function.category
    };
    previous.iter().zip(current).take_while(is_same).count()
}

pub fn held_segment(segment: &SegmentReading) -> HeldSegmentOutput {
    HeldSegmentOutput {
        start: segment.start,
        end: segment.end,
        reading: reading_output(&segment.label, segment.reading.function.category),
        trace: None,
    }
}
