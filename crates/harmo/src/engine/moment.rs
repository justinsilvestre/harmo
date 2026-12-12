//! The point that the search has reached in the score.

use super::hypothesis::HypothesisId;
use super::layers::Layers;
use crate::engine::layers::history::History;
use crate::memory::bass::BassMemory;
use crate::memory::pitch::PitchMemory;
use crate::score::slicing::Slice;

/// The slice that the search hears now, within the score,
/// and what both layers have kept from the slices before it.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    pub slices: &'a [Slice],
    pub index: usize,
    pub layers: &'a Layers,
}

impl<'a> Moment<'a> {
    pub fn slice(&self) -> &'a Slice {
        &self.slices[self.index]
    }

    /// Returns the score's slices with the pitch memory of each slice heard.
    pub fn heard(&self) -> (&'a [Slice], &'a [PitchMemory]) {
        (self.slices, &self.layers.pitch)
    }

    /// Returns the bass the listener holds at the slice, or none where it is not yet kept.
    pub fn bass_memory(&self) -> BassMemory {
        self.layers.bass.get(self.index).copied().unwrap_or_default()
    }

    /// Returns the history of a layer's segments up to and including the last segment of a hypothesis.
    pub fn history<U>(&self, last: HypothesisId<U>) -> History<'a, U> {
        History::new(self.layers, self.slices, last)
    }
}
