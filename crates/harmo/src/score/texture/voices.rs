//! The note before and the note after each note in its own implied voice (docs/design/listener-state.md, decision
//! 37): where a line leaps away from a note and comes back to it, or to a step from it, as an implied voice, the
//! return is the note's next in that voice, and the note is the return's previous. A turn's end does not change
//! this: a note no longer heard as sounding is still continued by the next note of its voice.

use super::figure::Figures;
use super::line_notes::{LineNote, LineNotes};
use crate::score::slicing::SliceNote;
use std::collections::HashMap;

/// The notes of the implied voices, each linked to the notes next to it in its voice.
#[derive(Clone, Debug, Default)]
pub struct Voices {
    /// Each line note, by its onset and sound: (slice, part, voice, pitch).
    index: HashMap<(usize, u16, u16, i32), usize>,
    /// For a note, the note of its voice after it and the slice from which that is heard.
    next: HashMap<usize, Link>,
    /// For a note, the note of its voice before it and the slice from which that is heard.
    previous: HashMap<usize, Link>,
}

/// A note next to another in its implied voice, heard as such from slice `shown_at`.
#[derive(Clone, Copy, Debug)]
struct Link {
    note: usize,
    shown_at: usize,
}

/// A note of an implied voice: where it is struck, and the note.
#[derive(Clone, Copy, Debug)]
pub struct VoiceNote {
    pub onset: usize,
    pub note: SliceNote,
}

impl Voices {
    /// Links the notes of the implied voices that the figures show.
    pub fn new(lines: &LineNotes, figures: &Figures) -> Voices {
        let mut voices = Voices::default();
        for (at, line_note) in lines.notes.iter().enumerate() {
            voices.index.insert(key(line_note.onset, &line_note.note), at);
        }
        for r in figures.returns.iter().filter(|r| r.is_implied_voice) {
            voices.next.insert(r.note, Link { note: r.by, shown_at: r.shown_at });
            let is_nearer = |old: &Link| lines.notes[old.note].onset < lines.notes[r.note].onset;
            if voices.previous.get(&r.by).is_none_or(is_nearer) {
                voices.previous.insert(r.by, Link { note: r.note, shown_at: r.shown_at });
            }
        }
        voices
    }

    /// Returns the note after `note`, struck at slice `onset`, in its implied voice, where that voice is shown by
    /// slice `report`.
    pub fn next(
        &self,
        notes: &[LineNote],
        (onset, note): (usize, &SliceNote),
        report: usize,
    ) -> Option<VoiceNote> {
        self.linked(notes, &self.next, (onset, note), report)
    }

    /// Returns the note before `note`, struck at slice `onset`, in its implied voice, where that voice is shown by
    /// slice `report`.
    pub fn previous(
        &self,
        notes: &[LineNote],
        (onset, note): (usize, &SliceNote),
        report: usize,
    ) -> Option<VoiceNote> {
        self.linked(notes, &self.previous, (onset, note), report)
    }

    fn linked(
        &self,
        notes: &[LineNote],
        links: &HashMap<usize, Link>,
        (onset, note): (usize, &SliceNote),
        report: usize,
    ) -> Option<VoiceNote> {
        let at = self.index.get(&key(onset, note))?;
        let link = links.get(at).filter(|link| link.shown_at <= report)?;
        let linked = &notes[link.note];
        Some(VoiceNote { onset: linked.onset, note: linked.note })
    }
}

fn key(onset: usize, note: &SliceNote) -> (usize, u16, u16, i32) {
    (onset, note.part, note.voice, note.midi)
}
