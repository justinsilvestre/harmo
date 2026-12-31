//! The bass that a chord has from its start, though it comes in only after the chord's other notes (decision 73 of
//! docs/design/listener-state.md): the bass line rests while the upper voices begin the chord, or it holds a note over that
//! resolves by step to the chord's bass.

use super::chord_bass::leaves;
use super::leading_bass::is_figure_note;
use crate::offers::beat::BEAT_LEVEL;
use crate::offers::evidence::notes::{NotesFound, identifying_members};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::stray::unresolved_notes;
use crate::rules::chord::sounding;
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::score::lines::{Adjacent, is_same_line, next_in_line, onset_index};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;

/// For trials only: which parts of the rule are on.
pub fn trial(part: char) -> bool {
    static PARTS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PARTS.get_or_init(|| std::env::var("HARMO_T").unwrap_or_default()).contains(part)
}

/// The loose form of `entering`, for trials: q, no note of a quick figure; W, no whole chord at the moment; b, on a beat.
pub fn entering_loosely(
    slices: &[Slice],
    (start, now, end): (usize, usize, usize),
    chord: Chord,
    bass: Tpc,
) -> Option<NotesFound> {
    let lowest = slices[now].bass()?;
    if !unresolved_notes(slices, chord, end, now).is_empty()
        || trial('W') && sounding::state_a_whole_chord(&slices[now].notes)
    {
        return None;
    }
    let is_in_line =
        |at: usize, note: &SliceNote| slices[at].notes.iter().any(|other| is_same_line(other, note));
    let rests = |note: &SliceNote| (start..=now).all(|at| !is_in_line(at, note));
    let comes_in =
        |at: usize| slices[at].bass().filter(|note| note.attacked && note.midi < lowest.midi && rests(note));
    let at = (now + 1..=end)
        .take_while(|&at| !leaves(slices, chord, at, None))
        .find(|&at| comes_in(at).is_some())?;
    let note = HeardNote::lowest(slices, at)?;
    if pitch_class(note.tpc()) != pitch_class(bass)
        || trial('b') && slices[at].metric_level < BEAT_LEVEL
        || trial('t') && slices[start..=now].iter().all(|slice| slice.metric_level < slices[at].metric_level)
        || trial('q') && is_figure_note(slices, at, note.note(slices))
    {
        return None;
    }
    let members = identifying_members(slices, (start, end), chord).ok()?;
    let also = HeardNotes::found(HeardNote::lowest(slices, now).into_iter());
    Some(NotesFound { bass: note, members, also })
}

/// Returns the notes by which a chord held from slice `start` to slice `end` is heard at the moment over `bass`, though the bass
/// line rests there, if it is: the line comes in under the chord with that note before the music leaves the chord, below all that has
/// sounded since the moment, and the chord has had no bass but the notes of the lines sounding at the moment. It comes in on a beat, and not as a
/// note of a quick figure, and the notes of the moment state no whole chord, which would have a bass of its own.
pub fn entering(
    slices: &[Slice],
    (start, now, end): (usize, usize, usize),
    chord: Chord,
    bass: Tpc,
) -> Option<NotesFound> {
    let lowest = slices[now].bass()?;
    if sounding::state_a_whole_chord(&slices[now].notes)
        || !unresolved_notes(slices, chord, end, now).is_empty()
    {
        return None;
    }
    let is_in_line =
        |at: usize, note: &SliceNote| slices[at].notes.iter().any(|other| is_same_line(other, note));
    // The bass on the downbeat is "the primary bass note in the measure" (Kostka, Payne and Almén 2023, p. 115), so one of an earlier
    // measure doesn't tell what the bass of this one is.
    let is_since =
        |&at: &usize| slices[at].measure == slices[now].measure && !leaves(slices, chord, at, None);
    let mut since = (0..=now).rev().take_while(is_since);
    if !since.all(|at| slices[at].bass().is_none_or(|note| is_in_line(now, note))) {
        return None;
    }
    let comes_in = |at: usize| {
        slices[at].bass().filter(|note| note.attacked && note.midi < lowest.midi && !is_in_line(now, note))
    };
    let at = (now + 1..=end)
        .take_while(|&at| !leaves(slices, chord, at, None))
        .find(|&at| comes_in(at).is_some())?;
    let note = HeardNote::lowest(slices, at)?;
    if pitch_class(note.tpc()) != pitch_class(bass)
        || slices[at].metric_level < BEAT_LEVEL
        || is_figure_note(slices, at, note.note(slices))
    {
        return None;
    }
    let members = identifying_members(slices, (start, end), chord).ok()?;
    let also = HeardNotes::found(HeardNote::lowest(slices, now).into_iter());
    Some(NotesFound { bass: note, members, also })
}

/// Returns the notes by which a chord held to slice `end` is heard at the moment over `bass`, though the bass line still holds a note
/// outside the chord there, if it is: the line goes from that note by step to the chord's bass before the music leaves the chord,
/// and no note of the chord has been its bass since slice `start`, where it began. The note is struck on a stronger beat than the one it goes to,
/// and others sound with it.
pub fn suspended(
    slices: &[Slice],
    (start, now, end): (usize, usize, usize),
    chord: Chord,
    bass: Tpc,
) -> Option<NotesFound> {
    let lowest = slices[now].bass()?;
    let is_member = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_some();
    let has_had_bass = || (start..=now).any(|at| slices[at].bass().is_some_and(is_member));
    if is_member(lowest)
        || !trial('S') && slices[now].is_single_line()
        || has_had_bass()
        || !unresolved_notes(slices, chord, end, now).is_empty()
    {
        return None;
    }
    let until = slices.last().map_or(0.0, |slice| slice.start + slice.duration);
    let Adjacent::Note { slice, .. } = next_in_line(slices, now, lowest, until) else { return None };
    let note =
        HeardNote::lowest(slices, slice).filter(|note| pitch_class(note.tpc()) == pitch_class(bass))?;
    let onset = onset_index(slices, now, lowest);
    let is_accented =
        (onset..slice).map(|at| slices[at].metric_level).max() > Some(slices[slice].metric_level);
    if slice > end
        || !trial('S') && !is_accented
        || (now + 1..=slice).any(|at| leaves(slices, chord, at, None))
    {
        return None;
    }
    let members = identifying_members(slices, (start, end), chord).ok()?;
    let held = HeardNote::find(slices, onset, |note| note.midi == lowest.midi);
    Some(NotesFound { bass: note, members, also: HeardNotes::found(held.into_iter()) })
}
