//! Re-evaluates the key layer's scoring hooks on one segment of a key hypothesis.

use crate::engine::finding::{Explainer, Finding};
use crate::engine::hypothesis::Admission;
use crate::engine::key::contexts::{KeyCloseContext, KeyHistory, KeySliceContext, KeyTransitionContext};
use crate::engine::key::hooks::{KeyHook, KeySliceFn};
use crate::engine::layers::Layers;
use crate::engine::model::{KeyHypothesisId, KeySegment, Reading};
use crate::memory::pitch::PitchMemory;
use crate::score::slicing::Slice;

/// What the key layer's hooks received when they scored one segment.
pub struct KeyTrace<'a> {
    layers: &'a Layers,
    slices: &'a [Slice],
    /// Index of the first slice in the segment, and one past the last.
    span: (usize, usize),
    segment: KeySegment,
    reading: Reading,
    previous: Option<KeySegment>,
    /// The last hypothesis of the segment before, or `KeyHypothesisId::NONE`.
    previous_hypothesis: KeyHypothesisId,
    /// The segment's own last hypothesis.
    last: KeyHypothesisId,
}

impl<'a> KeyTrace<'a> {
    /// Returns what the hooks received for the segment that a key hypothesis ends in,
    /// given the segment's span of slices.
    pub fn of(layers: &'a Layers, slices: &'a [Slice], last: KeyHypothesisId, span: (usize, usize)) -> Self {
        Self::after(layers, slices, (layers.key.get(last).previous, last), span)
    }

    /// Returns what the hooks would receive for the segment that `last` ends in had it opened after
    /// `previous_hypothesis` rather than after its own parent.
    pub fn after(
        layers: &'a Layers,
        slices: &'a [Slice],
        (previous_hypothesis, last): (KeyHypothesisId, KeyHypothesisId),
        span: (usize, usize),
    ) -> Self {
        let segment = layers.segment(last);
        let previous =
            (previous_hypothesis != KeyHypothesisId::NONE).then(|| layers.segment(previous_hypothesis));
        let reading = segment.reading();
        KeyTrace { layers, slices, span, segment, reading, previous, previous_hypothesis, last }
    }

    /// Returns a scoring hook's unweighted evidence for the segment, or `None` for a hook that does not score.
    pub fn raw(&self, hook: KeyHook, params: &[f64]) -> Option<f32> {
        let (first, end) = self.span;
        let transition = KeyTransitionContext::new(
            self.previous.as_ref(),
            &self.reading,
            &self.slices[first],
            KeyHistory::new(self.layers, self.slices, self.previous_hypothesis),
        );
        Some(match hook {
            KeyHook::Slice(f) => self.slice_sum(f, params),
            KeyHook::Transition(f) => f(&transition, params),
            KeyHook::Departure(f) => transition.departure().map_or(0.0, |context| f(&context, params)),
            KeyHook::Close(f) => {
                let (slices, next_slice) = (&self.slices[first..end], self.slices.get(end));
                let history = KeyHistory::new(self.layers, self.slices, self.last);
                f(&KeyCloseContext { segment: &self.segment, slices, next_slice, history }, params)
            }
            KeyHook::Propose(_) | KeyHook::Interpret(_) | KeyHook::RivalCandidate(_) | KeyHook::Admit(_) => {
                return None;
            }
        })
    }

    /// Returns the rule that kept the segment's reading as a candidate past the limit on candidates,
    /// with its cost, if any.
    pub fn admitted(&self) -> Option<Admission> {
        self.layers.key.get(self.last).admitted
    }

    /// Runs a key explainer on the segment as its hook was run, recording what it finds,
    /// and returns its unweighted evidence, or `None` for an explainer of the chord layer.
    pub fn explain(&self, explainer: Explainer, params: &[f64], findings: &mut Vec<Finding>) -> Option<f32> {
        let (first, end) = self.span;
        let transition = KeyTransitionContext::new(
            self.previous.as_ref(),
            &self.reading,
            &self.slices[first],
            KeyHistory::new(self.layers, self.slices, self.previous_hypothesis),
        );
        Some(match explainer {
            Explainer::KeySlice(f) => (first..end)
                .map(|i| {
                    f(&KeySliceContext::at(self.heard(), i, &self.reading, i == first), params, findings)
                })
                .sum(),
            Explainer::KeyTransition(f) => f(&transition, params, findings),
            Explainer::KeyDeparture(f) => {
                transition.departure().map_or(0.0, |context| f(&context, params, findings))
            }
            Explainer::KeyClose(f) => {
                let (slices, next_slice) = (&self.slices[first..end], self.slices.get(end));
                let history = KeyHistory::new(self.layers, self.slices, self.last);
                f(&KeyCloseContext { segment: &self.segment, slices, next_slice, history }, params, findings)
            }
            _ => return None,
        })
    }

    fn heard(&self) -> (&'a [Slice], &'a [PitchMemory]) {
        (self.slices, &self.layers.pitch)
    }

    fn slice_sum(&self, f: KeySliceFn, params: &[f64]) -> f32 {
        let (first, end) = self.span;
        let context = |i: usize| KeySliceContext::at(self.heard(), i, &self.reading, i == first);
        (first..end).map(|i| f(&context(i), params)).sum()
    }
}
