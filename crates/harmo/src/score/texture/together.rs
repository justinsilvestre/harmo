//! The notes heard together, which the chord conditions read where the texture is on (docs/design/listener-state.md,
//! decisions 37 and 39): the notes heard at a slice, and the notes one turn of a figure strikes. A seventh chord's
//! root and seventh count as heard only where both lie in one of these groups.

use super::analysis::TextureAnalysis;
use crate::score::slicing::{Slice, SliceNote};

impl TextureAnalysis {
    /// Returns the pitch classes heard at slice `at` once slice `report` has sounded, one bit each: those sounding
    /// and those of the implied voices heard there (`heard_at`).
    pub fn classes_at(&self, slices: &[Slice], at: usize, report: usize) -> u16 {
        let heard = self.notes_at(slices, at, report);
        heard.iter().fold(0, |set, heard| set | 1 << heard.note.midi.rem_euclid(12))
    }

    /// Returns the groups of notes heard together at slice `at` once slice `report` has sounded: the notes heard
    /// there (`heard_at`), and, for each turn of a figure over the slice whose end has sounded by `report`, the
    /// notes the turn has struck by the slice.
    pub fn together_at(&self, slices: &[Slice], at: usize, report: usize) -> Vec<Vec<SliceNote>> {
        let heard = self.notes_at(slices, at, report).into_iter().map(|heard| heard.note).collect();
        let covering = self.turns_covering.get(at).map_or(&[][..], |c| &c[..]);
        let turns = covering.iter().map(|&i| &self.turns[i as usize]).filter(|turn| turn.ends <= report);
        let struck_by = |turn: &super::analysis::TurnNotes| {
            turn.notes.iter().take_while(|(onset, _)| *onset <= at).map(|(_, note)| *note).collect()
        };
        std::iter::once(heard).chain(turns.map(struck_by)).collect()
    }
}
