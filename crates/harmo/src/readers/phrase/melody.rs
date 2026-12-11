//! The melody whose gaps the gap rule reads: the notes of one voice, as the score writes them.

use crate::score::model::Score;

/// A note of the melody: when it begins and how long it sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MelodyNote {
    pub onset: f64,
    pub duration: f64,
}

/// Returns the melody of a score, the notes of its melody voice (see `Score::melody_voice`). Where the
/// voice sounds several notes at once, the melody takes the highest, held for the longest of them.
pub fn melody_of(score: &Score) -> Vec<MelodyNote> {
    let Some(voice) = score.melody_voice() else { return vec![] };
    let mut notes: Vec<(f64, f64, i32)> = score
        .notes
        .iter()
        .filter(|note| note.part == 0 && note.voice == voice && !note.tied_from_previous)
        .map(|note| (note.onset, note.duration, note.midi))
        .collect();
    notes.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.2.cmp(&a.2)));
    let mut melody: Vec<MelodyNote> = Vec::with_capacity(notes.len());
    for (onset, duration, _) in notes {
        match melody.last_mut() {
            Some(last) if (last.onset - onset).abs() < 1e-6 => last.duration = last.duration.max(duration),
            _ => melody.push(MelodyNote { onset, duration }),
        }
    }
    melody
}
