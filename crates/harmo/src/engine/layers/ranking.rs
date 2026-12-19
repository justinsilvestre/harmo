//! A layer's ranking at one slice: the hypotheses it stored at that slice, best first.

use crate::engine::hypothesis::HypothesisId;
use std::marker::PhantomData;

/// The hypotheses of the layer whose unit is `U` that were stored at one slice, best first.
/// Each is ranked by the best complete interpretation that reads it,
/// so the key layer's ranking at a slice is the hypotheses held after it.
pub struct Ranking<U> {
    start: u32,
    end: u32,
    unit: PhantomData<fn() -> U>,
}

impl<U> Ranking<U> {
    /// A ranking that holds no hypotheses.
    pub const EMPTY: Ranking<U> = Ranking::new(0, 0);

    /// The ranking of the hypotheses with indices from `start` up to but not including `end`.
    pub const fn new(start: u32, end: u32) -> Ranking<U> {
        Ranking { start, end, unit: PhantomData }
    }

    pub fn len(&self) -> usize {
        (self.end - self.start) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    /// Returns the hypothesis at a position (0 = best).
    pub fn get(&self, position: usize) -> HypothesisId<U> {
        assert!(position < self.len(), "position {position} is outside a ranking of {}", self.len());
        HypothesisId::new(self.start + position as u32)
    }

    /// Returns the best hypothesis, if any.
    pub fn first(&self) -> Option<HypothesisId<U>> {
        (!self.is_empty()).then(|| HypothesisId::new(self.start))
    }

    /// Returns the position of a hypothesis (0 = best), or `None` if the ranking does not hold it.
    pub fn position(&self, hypothesis: HypothesisId<U>) -> Option<usize> {
        (self.start..self.end).contains(&hypothesis.0).then(|| (hypothesis.0 - self.start) as usize)
    }

    /// Returns the hypotheses, best first.
    pub fn iter(&self) -> impl Iterator<Item = HypothesisId<U>> + use<U> {
        (self.start..self.end).map(HypothesisId::new)
    }
}

// These are written out because deriving them would require them of `U` as well.
impl<U> Clone for Ranking<U> {
    fn clone(&self) -> Ranking<U> {
        *self
    }
}

impl<U> Copy for Ranking<U> {}

impl<U> std::fmt::Debug for Ranking<U> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Ranking({}..{})", self.start, self.end)
    }
}
