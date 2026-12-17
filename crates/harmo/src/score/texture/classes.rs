//! The pitch classes found at a slice, which the chord conditions read where `texture_entry` is on
//! (docs/design/listener-state.md, decision 37).

use super::analysis::TextureAnalysis;
use crate::score::slicing::Slice;

impl TextureAnalysis {
    /// Returns the pitch classes found at slice `at` once slice `report` has sounded, one bit each: those sounding
    /// and those of the implied voices found there (`notes_at`).
    pub fn classes_at(&self, slices: &[Slice], at: usize, report: usize) -> u16 {
        let found = self.notes_at(slices, at, report);
        found.iter().fold(0, |set, found| set | 1 << found.note.midi.rem_euclid(12))
    }
}
