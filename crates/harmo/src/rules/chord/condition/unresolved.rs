//! Notes outside the chord, judged by how their own line leaves them (decision 10 of
//! docs/design/listener-state.md): a note whose leaving fits no kind of nonchord tone is a chord tone, and a
//! chord that lacks it is ruled out ("any note that fails any of these rules must be a chord tone",
//! Condit-Schultz et al. 2018, p. 68). A note whose leaving lies past the look-ahead is held as of a kind not
//! yet shown and judged once its leaving is heard, as is a note that sounds to the last slice heard, since the
//! music after it is not yet heard.
//!
//! The sources class a tone by its approach and name no kind for a line that enters on it, so a note entering
//! after silence and left by step is taken as an appoggiatura. Nor do they name one for a line that stops on a
//! note, as an inner voice of a keyboard texture does: such a note is not left at all, so its line shows no
//! leaving that fits no kind, and it rules no chord out. A note approached and left by leap is a free
//! anticipation only where it belongs to the next chord (Kostka, Payne and Almén 2023, pp. 186, 209): it is
//! held until the chord changes, and rules the chord out if its line moves on first.
//!
//! Whether the tones a passing tone connects may be nonchord tones themselves is open (KPA p. 187 against
//! Burstein and Straus 2016, p. 129), so a note that follows another note outside the chord is judged as any other.

use super::Ruled;
use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::{ChordListening, Unresolved};
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::rules::chord::nonchord_tone::{Motion, NoteLine, pedal_onset};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::score::lines::sounds_to_end;
use crate::score::slicing::{Slice, SliceNote};

/// What a note outside the chord is, as far as its line has been heard.
enum Verdict {
    Explained,
    NotYetShown,
    AwaitsNextChord,
    NoKind,
}

/// Judges the notes outside the context's chord whose kind was not yet shown before its slice, and returns
/// those still not shown.
pub fn carried(context: &ChordSliceContext, before: &ChordListening) -> Result<Vec<Unresolved>, Ruled> {
    let until = context.slice.start + LOOK_AHEAD;
    let mut kept = Vec::new();
    for unresolved in before.unresolved() {
        let note = context.slices[unresolved.onset].notes[unresolved.note];
        let line = NoteLine::heard_until(context.slices, unresolved.onset, &note, until);
        let moved_on = line.next_at.is_some_and(|(slice, _)| slice <= context.index);
        let verdict = match unresolved.awaits_next_chord {
            true if moved_on => Verdict::NoKind,
            true => Verdict::AwaitsNextChord,
            false => verdict(context, (unresolved.onset, &line), unresolved.held_into_chord),
        };
        match verdict {
            Verdict::NoKind if no_kind_rules_nothing() => {}
            Verdict::NoKind if unresolved.awaits_next_chord => return Err(Ruled::UnansweredAnticipation),
            Verdict::NoKind => return Err(Ruled::NoKind),
            Verdict::AwaitsNextChord if moved_on && no_kind_rules_nothing() => {}
            Verdict::AwaitsNextChord if moved_on => return Err(Ruled::UnansweredAnticipation),
            Verdict::Explained => {}
            Verdict::NotYetShown => kept.push(unresolved),
            Verdict::AwaitsNextChord => kept.push(Unresolved { awaits_next_chord: true, ..unresolved }),
        }
    }
    Ok(kept)
}

/// Judges the notes outside the context's chord that its slice brings: every note sounding where the segment
/// opens, and the notes struck later. Returns those whose kind is not yet shown.
pub fn struck(context: &ChordSliceContext) -> Result<Vec<Unresolved>, Ruled> {
    let mut kept = Vec::new();
    let notes = context.slice.notes.iter().enumerate();
    let judged = notes.filter(|(_, note)| context.is_opening || note.attacked);
    let outside = judged.filter(|(_, note)| context.chord.member_index_enharmonic(note.tpc).is_none());
    for (index, note) in outside {
        let line = NoteLine::of(context.slices, context.index, note);
        let held_into_chord = context.is_opening && line.held;
        let unresolved =
            Unresolved { onset: context.index, note: index, held_into_chord, awaits_next_chord: false };
        match verdict(context, (context.index, &line), held_into_chord) {
            Verdict::NoKind if no_kind_rules_nothing() => {}
            Verdict::NoKind => return Err(Ruled::NoKind),
            Verdict::Explained => {}
            Verdict::NotYetShown => kept.push(unresolved),
            Verdict::AwaitsNextChord => kept.push(Unresolved { awaits_next_chord: true, ..unresolved }),
        }
    }
    Ok(kept)
}

/// Reports whether the trial of decision 10's alternative is on, under which a note whose leaving fits no kind
/// rules no chord out.
fn no_kind_rules_nothing() -> bool {
    is_on(Alternative::NoKindRulesNothing)
}

/// Judges a note outside the context's chord, struck at slice `onset`, by its line as heard so far. The bass
/// held under the chord, which began as a member of the chord before, is a pedal point however its line
/// strikes it, since a pedal "may be struck again or broken by rests" (Kostka, Payne and Almén 2023,
/// pp. 210–211). So is a note above it whose pitch class its line has sounded on, held or struck again, from a
/// slice where the notes sounded a whole major or minor triad that has it as a member: pedal points "occasionally
/// occur in parts other than the bass, in which case they are referred to as inverted pedal points" (p. 211).
fn verdict(context: &ChordSliceContext, (onset, line): (usize, &NoteLine), held_into_chord: bool) -> Verdict {
    let pitch_class = line.note().midi.rem_euclid(12);
    let began_as_chord_tone = is_upper_pedal(context.slices, onset, &line.note())
        || context
            .held_bass
            .is_some_and(|held| held.began_as_chord_tone && held.midi.rem_euclid(12) == pitch_class);
    let is_bass = context.slices[onset].bass().is_some_and(|bass| bass.midi == line.note().midi);
    if line.kind(held_into_chord, began_as_chord_tone).is_some() || (began_as_chord_tone && is_bass) {
        return Verdict::Explained;
    }
    if sounds_to_end(context.slices, onset, &line.note()) {
        return Verdict::NotYetShown;
    }
    match (line.approach(), line.departure()) {
        (Motion::Leap(_), Motion::Leap(_)) => Verdict::AwaitsNextChord,
        (Motion::Silence, Motion::Step(_)) => Verdict::Explained,
        (_, Motion::Silence) => Verdict::Explained,
        (_, Motion::Beyond) => Verdict::NotYetShown,
        _ => Verdict::NoKind,
    }
}

/// Reports whether a note struck at slice `onset` goes on a pitch class that its line has sounded since an earlier
/// slice, where it was a member of a major or minor triad whose three notes sounded: a pedal point that "begins as
/// a chord tone" (Kostka, Payne and Almén 2023, p. 210), above the bass.
fn is_upper_pedal(slices: &[Slice], onset: usize, note: &SliceNote) -> bool {
    let start = pedal_onset(slices, onset, note);
    let pitch_class = note.midi.rem_euclid(12);
    (start..onset).any(|index| is_triad_member(&slices[index], pitch_class))
}

/// Reports whether a pitch class is a member of a major or minor triad whose three notes sound in the slice.
fn is_triad_member(slice: &Slice, pitch_class: i32) -> bool {
    let classes = slice.notes.iter().fold(0u16, |set, n| set | 1 << n.midi.rem_euclid(12));
    let sounds = |pc: i32| classes & 1 << pc.rem_euclid(12) != 0;
    let holds = |root: i32, triad: &[i32; 3]| {
        triad.iter().all(|&interval| sounds(root + interval))
            && triad.iter().any(|&interval| (root + interval).rem_euclid(12) == pitch_class)
    };
    (0..12).any(|root| [[0, 4, 7], [0, 3, 7]].iter().any(|triad| holds(root, triad)))
}
