//! Grace notes that give the bass. A grace note has no length in the notation, and nearly all of them decorate the note
//! they come before, so the reader leaves them out. But a pianist whose hand can't span a chord strikes its bass first, and
//! the bass is then written as a grace note. Of such notes in Beethoven's op. 101, Aldwell, Schachter and Cadwallader say:
//! "some of the bass tones are written as grace notes; they are, nonetheless, main tones, not decorations" (2019, p. 607).
//!
//! The sources give no rule for telling these from decorations. That it is so by the conditions of `bass_of` is our
//! inference.

use super::model::Note;
use crate::pitch::Tpc;

/// The widest step, in semitones. A grace note no further from the next note decorates it.
const STEP: i32 = 2;

/// Grace notes written one after another, or as a chord, before the note they belong to.
#[derive(Clone, Debug)]
pub struct GraceGroup {
    /// The index of the note they come before, among its part's notes.
    pub main: usize,
    /// The spelling and pitch of each, in the order written.
    pub pitches: Vec<(Tpc, i32)>,
}

/// Adds the bass that each group of the score's lowest staff gives, if any, as a note struck with the note it comes before
/// and held as long. `first` is the index in `notes` of the first note of the part that the groups belong to.
pub fn add_grace_basses(notes: &mut Vec<Note>, first: usize, groups: &[GraceGroup]) {
    let basses: Vec<Note> = groups.iter().filter_map(|group| bass_of(group, first, notes)).collect();
    notes.extend(basses);
}

/// Returns the first grace note of a group where it is the bass of the chord that follows: it lies below every note
/// sounding there, and leaps up both to the note written after it and to the note the group comes before. So a slide,
/// a turn and an appoggiatura are left out. A line alone or in octaves has no bass, so what leaps up into one decorates it.
fn bass_of(group: &GraceGroup, first: usize, notes: &[Note]) -> Option<Note> {
    let main = notes.get(first + group.main)?;
    let &(tpc, midi) = group.pitches.first()?;
    let next = group.pitches.get(1).map_or(main.midi, |&(_, next)| next);
    let sounding =
        || notes.iter().filter(|note| note.onset <= main.onset && note.onset + note.duration > main.onset);
    let lowest = sounding().map(|note| note.midi).min()?;
    let is_line = sounding().all(|note| (note.midi - main.midi) % 12 == 0);
    let is_bass = midi < lowest && !is_line && next - midi > STEP && main.midi - midi > STEP;
    is_bass.then_some(Note { tpc, midi, tied_from_previous: false, has_fermata: false, ..*main })
}
