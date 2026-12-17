//! A note's line read within implied voices (docs/design/listener-state.md, decision 37): where its line has split
//! into implied voices, the note before and the notes after it are those of its own voice, once that voice is shown
//! by the report point, and the leap from one implied voice to another is neither approach nor leaving. A note
//! whose voice is not yet shown is read along its line, as is a note its line makes a neighbor group of, since the
//! neighbor group is the one figure the sources give that leaps from one nonchord tone to another (KPA p. 207).

use super::{MAX_FOLLOWING, Motion, NonchordKind, NoteLine, adjacent_note};
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::heard::lagged_slice;
use crate::score::lines::{Adjacent, next_in_line, onset_index, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::score::texture::TextureAnalysis;
use crate::score::texture::voices::VoiceNote;

impl NoteLine {
    /// Returns `line`, the line of note `note` of slice `index` as heard until `until`, read within the implied
    /// voices that `hearing` shows by the slice that `until` reaches.
    pub fn in_voices(
        self,
        hearing: &TextureAnalysis,
        slices: &[Slice],
        (index, until): (usize, f64),
    ) -> NoteLine {
        if self.moving_kind() == Some(NonchordKind::NeighborGroup) {
            return self;
        }
        let report = lagged_slice(slices, index, until - slices[index].start);
        let reader = VoiceReader { hearing, slices, report, until };
        let onset = onset_index(slices, index, &self.note);
        if is_on(Alternative::VoiceLeavingShown)
            && hearing.next_in_voice((onset, &self.note), report).is_none()
        {
            return self;
        }
        let previous = reader.previous((onset, self.note));
        let before_previous = previous.and_then(|(at, p)| reader.previous((onset_index(slices, at, &p), p)));
        let (positions, end) = reader.following((index, self.note));
        NoteLine {
            previous: previous.map(|(_, p)| p),
            before_previous: before_previous.map(|(_, p)| p),
            following: positions.iter().map(|&(slice, at)| slices[slice].notes[at]).collect(),
            next_at: positions.first().copied(),
            after_next_at: positions.get(1).copied(),
            end,
            ..self
        }
    }
}

/// Follows notes through their implied voices as heard by slice `report`, and along their lines where no voice
/// is shown, no further than `until`.
struct VoiceReader<'a> {
    hearing: &'a TextureAnalysis,
    slices: &'a [Slice],
    report: usize,
    until: f64,
}

impl VoiceReader<'_> {
    /// Returns the note before the note struck at `onset`, with its slice. Where the note begins an implied voice
    /// and its line leapt to it from a note of another, that leap is no approach; whether the note then has none
    /// or keeps its line's is open, and `Alternative::VoiceEntryUnapproached` gives it none.
    fn previous(&self, (onset, note): (usize, SliceNote)) -> Option<(usize, SliceNote)> {
        if let Some(voice_note) = self.hearing.previous_in_voice((onset, &note), self.report) {
            return Some((voice_note.onset, voice_note.note));
        }
        let in_line = adjacent_note(self.slices, previous_in_line(self.slices, onset, &note))?;
        let is_unapproached = is_on(Alternative::VoiceEntryUnapproached)
            && self.is_in_voice((onset, note))
            && self.is_in_voice((onset_index(self.slices, in_line.0, &in_line.1), in_line.1));
        (!is_unapproached).then_some(in_line)
    }

    /// Reports whether the note struck at `onset` belongs to an implied voice shown by the report point.
    fn is_in_voice(&self, (onset, note): (usize, SliceNote)) -> bool {
        self.hearing.next_in_voice((onset, &note), self.report).is_some()
            || self.hearing.previous_in_voice((onset, &note), self.report).is_some()
    }

    /// Returns where the notes after the note sounding at slice `index` are struck, up to `until`, and what ends
    /// them.
    fn following(&self, (index, note): (usize, SliceNote)) -> (Vec<(usize, usize)>, Motion) {
        let mut notes = Vec::new();
        let (mut at, mut current) = (index, note);
        while notes.len() < MAX_FOLLOWING {
            let onset = onset_index(self.slices, at, &current);
            let next = match self.hearing.next_in_voice((onset, &current), self.report) {
                Some(voice_note) => self.position(voice_note),
                None => next_in_line(self.slices, at, &current, self.until),
            };
            match next {
                Adjacent::Note { slice, index } => {
                    (at, current) = (slice, self.slices[slice].notes[index]);
                    notes.push((slice, index));
                }
                Adjacent::Silence => return (notes, Motion::Silence),
                Adjacent::Beyond => return (notes, Motion::Beyond),
            }
        }
        (notes, Motion::Beyond)
    }

    /// Returns where a note of a voice is struck, as its slice and its place among the slice's notes.
    fn position(&self, voice_note: VoiceNote) -> Adjacent {
        let notes = &self.slices[voice_note.onset].notes;
        let is_it = |n: &SliceNote| {
            n.part == voice_note.note.part
                && n.voice == voice_note.note.voice
                && n.midi == voice_note.note.midi
        };
        notes
            .iter()
            .position(is_it)
            .map_or(Adjacent::Silence, |index| Adjacent::Note { slice: voice_note.onset, index })
    }
}
