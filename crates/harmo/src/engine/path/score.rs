//! Scores a path of segments that the search need not have kept, by evaluating every rule along it.
//!
//! Rules are pure, so a path can be scored from its segments alone:
//! what the chord layer heard in each segment by its last slice, and the segment's function.

use crate::engine::hypothesis::{Admission, Hypothesis, HypothesisId};
use crate::engine::layers::{Layers, Store};
use crate::engine::model::{ChordSegment, Function, KeyHypothesisId};
use crate::engine::path::segments_of;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Analysis;
use crate::engine::trace::trace_hooks;
use crate::memory::pitch::PitchMemory;
use crate::score::slicing::Slice;
use std::collections::BTreeMap;

/// One segment of a path.
#[derive(Clone, Copy, Debug)]
pub struct PathSegment {
    /// Index of the first slice, and one past the last.
    pub slices: (usize, usize),
    /// The chord segment as the chord layer heard it by its last slice.
    pub heard: ChordSegment,
    pub function: Function,
    /// The rule that kept the segment's reading as a candidate past the limit on candidates, if any.
    pub admitted: Option<Admission>,
}

/// Returns the segments of the hypothesis ending at `last`, in order.
pub fn path_of(analysis: &Analysis, slices: &[Slice], last: KeyHypothesisId) -> Vec<PathSegment> {
    let layers = &analysis.layers;
    let segment = |s: &crate::engine::path::SegmentReading| {
        let heard = layers.segment(s.hypothesis);
        let admitted = layers.key.get(s.hypothesis).admitted;
        PathSegment { slices: s.slices, heard: heard.heard, function: heard.function, admitted }
    };
    segments_of(analysis, slices, last).iter().map(segment).collect()
}

/// Returns what the chord layer had heard of the segment that `last` ends in by the slice `at`,
/// which lies in that segment, following the hypothesis back slice by slice.
pub fn heard_by(layers: &Layers, last: KeyHypothesisId, at: usize) -> ChordSegment {
    let mut hypothesis = last;
    while layers.chord_hypothesis_of(hypothesis).reads as usize > at {
        hypothesis = layers.key.get(hypothesis).parent;
    }
    layers.chord_hypothesis_of(hypothesis).unit
}

/// Returns layers that hold the path as one hypothesis per segment in each layer, linked in order,
/// so that segment `i` ends in hypothesis `i` of both layers. Their scores are left at zero.
/// The layers hold the given pitch memory of the slices, and each hypothesis's memory formed along the path.
pub fn path_layers(path: &[PathSegment], (slices, pitch): (&[Slice], &[PitchMemory])) -> Layers {
    let chord = path.iter().enumerate().map(|(i, s)| Hypothesis {
        parent: previous(i),
        previous: previous(i),
        reads: s.slices.1 as u32 - 1,
        unit: s.heard,
        score: 0.0,
        admitted: None,
    });
    let key = path.iter().enumerate().map(|(i, s)| Hypothesis {
        parent: previous(i),
        previous: previous(i),
        reads: HypothesisId::new(i as u32),
        unit: s.function,
        score: 0.0,
        admitted: s.admitted,
    });
    let (chord, key) = (Store::of(chord.collect()), Store::of(key.collect()));
    let mut layers = Layers { chord, key, pitch: pitch.to_vec(), ..Layers::default() };
    layers.remember(slices);
    layers
}

/// Returns the index of the segment before segment `i`, or `HypothesisId::NONE` for the first.
fn previous<U>(i: usize) -> HypothesisId<U> {
    if i == 0 { HypothesisId::NONE } else { HypothesisId::new(i as u32 - 1) }
}

/// Returns each rule's weighted score along the path's segments from index `from` on, by rule id.
/// The slice hooks are counted only for segments before index `slice_hooks_until`,
/// since they read nothing but the segment's own slices and chord.
pub fn rule_scores(
    (layers, slices): (&Layers, &[Slice]),
    rules: &RuleSet,
    path: &[PathSegment],
    (from, slice_hooks_until): (usize, usize),
) -> BTreeMap<&'static str, f32> {
    let mut scores = BTreeMap::new();
    for (index, segment) in path.iter().enumerate().skip(from) {
        let last = HypothesisId::new(index as u32);
        let with_slice_hooks = index < slice_hooks_until;
        for c in trace_hooks(layers, (slices, segment.slices), rules, last, with_slice_hooks) {
            *scores.entry(c.rule).or_insert(0.0) += c.weighted;
        }
    }
    scores
}

/// Returns each segment's own rule scores along a path, slice hooks included.
pub fn segment_rule_scores(
    (layers, slices): (&Layers, &[Slice]),
    rules: &RuleSet,
    path: &[PathSegment],
) -> Vec<BTreeMap<&'static str, f32>> {
    let segment_scores = |(index, segment): (usize, &PathSegment)| {
        let mut scores = BTreeMap::new();
        let last = HypothesisId::new(index as u32);
        for c in trace_hooks(layers, (slices, segment.slices), rules, last, true) {
            *scores.entry(c.rule).or_insert(0.0) += c.weighted;
        }
        scores
    };
    path.iter().enumerate().map(segment_scores).collect()
}
