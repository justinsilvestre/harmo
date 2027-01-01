//! The bass that a chord has from its start, though it comes in only after the chord's other notes (decision 73 of
//! docs/design/listener-state.md): the bass line rests while the upper voices begin the chord, or it holds a note over that
//! resolves by step to the chord's bass.

use super::chord_bass::leaves;
use crate::offers::beat::BEAT_LEVEL;
use crate::offers::evidence::notes::{NotesFound, identifying_members};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::stray::every_note_resolves;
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
    let is_in_line =
        |at: usize, note: &SliceNote| slices[at].notes.iter().any(|other| is_same_line(other, note));
    let has_rested = |note: &SliceNote| (start..=now).all(|at| !is_in_line(at, note));
    let comes_in = |at: usize| {
        slices[at].bass().is_some_and(|note| note.attacked && note.midi < lowest.midi && has_rested(note))
    };
    let at = (now + 1..=end).find(|&at| comes_in(at))?;
    let note = HeardNote::lowest(slices, at)?;
    // Whether the music leaves the chord takes longest to find out, so that is asked last.
    if pitch_class(note.tpc()) != pitch_class(bass)
        || !is_bass_of_upper_voices(slices, (start, now), at)
        || !every_note_resolves(slices, chord, end, now)
        || (now + 1..=at).any(|at| leaves(slices, chord, at, None))
    {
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
/// and no note of the chord has been its bass since slice `start`, where it began. The note it goes to falls on no stronger beat than
/// the chord has had, since suspensions "almost always fall on accented beats" (Kostka, Payne and Almén 2023, p. 195).
pub fn suspended(
    slices: &[Slice],
    (start, now, end): (usize, usize, usize),
    chord: Chord,
    bass: Tpc,
) -> Option<NotesFound> {
    let lowest = slices[now].bass()?;
    let is_member = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_some();
    let has_had_bass = || (start..=now).any(|at| slices[at].bass().is_some_and(is_member));
    if is_member(lowest) || has_had_bass() {
        return None;
    }
    let until = slices.last().map_or(0.0, |slice| slice.start + slice.duration);
    let Adjacent::Note { slice, .. } = next_in_line(slices, now, lowest, until) else { return None };
    let note =
        HeardNote::lowest(slices, slice).filter(|note| pitch_class(note.tpc()) == pitch_class(bass))?;
    let is_stronger = slices[start..=now].iter().all(|other| other.metric_level < slices[slice].metric_level);
    if is_stronger
        || slice > end
        || !every_note_resolves(slices, chord, end, now)
        || (now + 1..=slice).any(|at| leaves(slices, chord, at, None))
    {
        return None;
    }
    let members = identifying_members(slices, (start, end), chord).ok()?;
    let onset = onset_index(slices, now, lowest);
    let held = HeardNote::find(slices, onset, |note| note.midi == lowest.midi);
    Some(NotesFound { bass: note, members, also: HeardNotes::found(held.into_iter()) })
}

#[cfg(test)]
mod tests {
    use super::super::chord_bass::tests::slices;
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Quality;

    type Notes<'a> = &'a [(&'a str, i32)];

    /// Slices an eighth note long from a downbeat of 4/4, the notes below middle C in a line of their own.
    fn over_a_bass_line(specs: &[Notes]) -> Vec<Slice> {
        let mut slices = slices(specs);
        for note in slices.iter_mut().flat_map(|slice| &mut slice.notes) {
            note.voice = if note.midi < 60 { 9 } else { note.voice };
        }
        slices
    }

    fn of(root: &str, quality: Quality) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), quality)
    }

    /// Whether F minor, begun at slice `start`, is heard there over the A♭ with which the bass line comes in.
    fn comes_in_with_a_flat(specs: &[Notes], start: usize) -> bool {
        let (slices, chord) = (over_a_bass_line(specs), of("F", Quality::Minor));
        entering(&slices, (start, start, slices.len() - 1), chord, tpc_from_name("Ab").unwrap()).is_some()
    }

    const ALONE: Notes = &[("C", 72)];
    const WHOLE: Notes = &[("Ab", 44), ("C", 60), ("F", 65)];

    #[test]
    fn a_chord_is_heard_over_the_note_with_which_the_bass_line_comes_in() {
        assert!(comes_in_with_a_flat(&[ALONE, ALONE, WHOLE], 0));
        assert!(
            !comes_in_with_a_flat(&[ALONE, &[("D", 62), ("B", 71)], WHOLE], 0),
            "once the music has left the chord"
        );
        assert!(
            !comes_in_with_a_flat(&[&[("F", 53), ("C", 72)], ALONE, WHOLE], 0),
            "where the bass line had begun"
        );
    }

    #[test]
    fn a_bass_comes_in_on_a_beat_no_stronger_than_the_chord_has_had() {
        assert!(!comes_in_with_a_flat(&[ALONE, WHOLE], 0), "off the beat");
        assert!(!comes_in_with_a_flat(&[ALONE, ALONE, ALONE, ALONE, WHOLE], 2), "on a stronger beat");
    }

    #[test]
    fn a_line_alone_has_its_bass_from_the_next_beat_at_the_latest() {
        let late = |upper: Notes| comes_in_with_a_flat(&[upper, upper, upper, upper, WHOLE], 0);
        assert!(!late(ALONE));
        assert!(late(&[("C", 60), ("F", 65)]));
    }

    #[test]
    fn a_bass_that_comes_in_alone_is_a_note_of_the_line() {
        assert!(!comes_in_with_a_flat(&[ALONE, ALONE, &[("Ab", 44)]], 0));
    }

    #[test]
    fn a_chord_is_heard_over_the_note_to_which_a_held_bass_resolves() {
        let held: Notes = &[("C", 48), ("D", 62), ("G", 67)];
        let resolves = |next: Notes, start, held_on| {
            let mut slices = over_a_bass_line(&[&[("B", 47), ("D", 62), ("G", 67)], held, next]);
            slices[1].metric_level = held_on;
            suspended(&slices, (start, 1, 2), of("G", Quality::Major), tpc_from_name("B").unwrap()).is_some()
        };
        let resolved: Notes = &[("B", 47), ("D", 62), ("G", 67)];
        assert!(resolves(resolved, 1, 3));
        assert!(!resolves(resolved, 1, 1), "where it resolves on a stronger beat");
        assert!(!resolves(resolved, 0, 3), "where the chord has had a bass");
        assert!(!resolves(&[("E", 52), ("D", 62), ("G", 67)], 1, 3), "where the bass goes elsewhere");
    }
}
