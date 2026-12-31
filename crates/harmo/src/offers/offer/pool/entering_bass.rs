//! The bass that a chord has from its start, though it comes in only after the chord's other notes (decision 73 of
//! docs/design/listener-state.md): the bass line rests while the upper voices begin the chord, or it holds a note over that
//! resolves by step to the chord's bass.

use super::chord_bass::leaves;
use crate::offers::beat::BEAT_LEVEL;
use crate::offers::evidence::notes::{NotesFound, identifying_members};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::stray::unresolved_notes;
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::score::lines::{Adjacent, is_same_line, next_in_line, onset_index};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;

/// Returns the notes by which a chord held from slice `start` to slice `end` is heard at the moment over `bass`, though the bass
/// line rests there, if it is: a line that has rested since the chord began comes in with that note before the music leaves the
/// chord, below the notes of the moment, "the upper voices of a 5/3 chord whose bass is delayed" (Aldwell, Schachter and
/// Cadwallader 2019, p. 355). No note of the moment is left unresolved by the chord.
pub fn entering(
    slices: &[Slice],
    (start, now, end): (usize, usize, usize),
    chord: Chord,
    bass: Tpc,
) -> Option<NotesFound> {
    let lowest = slices[now].bass()?;
    if !unresolved_notes(slices, chord, end, now).is_empty() {
        return None;
    }
    let is_in_line =
        |at: usize, note: &SliceNote| slices[at].notes.iter().any(|other| is_same_line(other, note));
    let has_rested = |note: &SliceNote| (start..=now).all(|at| !is_in_line(at, note));
    let comes_in = |at: usize| {
        slices[at].bass().is_some_and(|note| note.attacked && note.midi < lowest.midi && has_rested(note))
    };
    let at = (now + 1..=end).take_while(|&at| !leaves(slices, chord, at, None)).find(|&at| comes_in(at))?;
    let note = HeardNote::lowest(slices, at)?;
    if pitch_class(note.tpc()) != pitch_class(bass) || !is_bass_of_upper_voices(slices, (start, now), at) {
        return None;
    }
    let members = identifying_members(slices, (start, end), chord).ok()?;
    let also = HeardNotes::found(HeardNote::lowest(slices, now).into_iter());
    Some(NotesFound { bass: note, members, also })
}

/// Reports whether the lowest note struck at slice `at` is the bass of what has sounded from slice `start` to the moment:
/// - It is struck on a beat, but on none stronger than the chord has had, since chords are best heard to begin on strong beats
///   (Temperley 2001, p. 150): on a stronger one it would be the bass of a chord that begins there.
/// - Other notes sound with it. Alone, it would be a note of the line that sounds by itself.
/// - Where one line sounds alone at the moment, no other beat comes between.
fn is_bass_of_upper_voices(slices: &[Slice], (start, now): (usize, usize), at: usize) -> bool {
    let level = slices[at].metric_level;
    let is_on_beat = |slice: &Slice| slice.metric_level >= BEAT_LEVEL;
    is_on_beat(&slices[at])
        && slices[start..=now].iter().any(|slice| slice.metric_level >= level)
        && !slices[at].is_single_line()
        && !(slices[now].is_single_line() && slices[now + 1..at].iter().any(is_on_beat))
}

/// Returns the notes by which a chord held to slice `end` is heard at the moment over `bass`, though the bass line still holds a note
/// outside the chord there, if it is: the line goes from that note by step to the chord's bass before the music leaves the chord,
/// and no note of the chord has been its bass since slice `start`, where it began.
pub fn suspended(
    slices: &[Slice],
    (start, now, end): (usize, usize, usize),
    chord: Chord,
    bass: Tpc,
) -> Option<NotesFound> {
    let lowest = slices[now].bass()?;
    let is_member = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_some();
    let has_had_bass = || (start..=now).any(|at| slices[at].bass().is_some_and(is_member));
    if is_member(lowest) || has_had_bass() || !unresolved_notes(slices, chord, end, now).is_empty() {
        return None;
    }
    let until = slices.last().map_or(0.0, |slice| slice.start + slice.duration);
    let Adjacent::Note { slice, .. } = next_in_line(slices, now, lowest, until) else { return None };
    let note =
        HeardNote::lowest(slices, slice).filter(|note| pitch_class(note.tpc()) == pitch_class(bass))?;
    if slice > end || (now + 1..=slice).any(|at| leaves(slices, chord, at, None)) {
        return None;
    }
    let members = identifying_members(slices, (start, end), chord).ok()?;
    let onset = onset_index(slices, now, lowest);
    let held = HeardNote::find(slices, onset, |note| note.midi == lowest.midi);
    Some(NotesFound { bass: note, members, also: HeardNotes::found(held.into_iter()) })
}
