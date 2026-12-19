//! Notes outside the chord, judged by how their own line leaves them (decision 10 of
//! docs/design/listener-state.md): a note whose leaving fits no kind of nonchord tone is a chord tone, and a
//! chord that lacks it is ruled out ("any note that fails any of these rules must be a chord tone",
//! Condit-Schultz et al. 2018, p. 68). A note whose leaving lies past the look-ahead is held as of a kind not
//! yet shown and judged once its leaving is heard, as is a note that sounds to the last slice heard, since the
//! music after it is not yet heard.
//!
//! The sources class a tone by its approach and name no kind for a line that enters on it, so a note entering after
//! silence and left by step is taken as an appoggiatura, and, where `Alternative::GroupAfterRest` is on, one left by
//! leap to the other neighbour of a chord tone sounding as it enters, and on to that tone, as the first tone of a
//! neighbor group. Nor do they
//! name one for a line that stops on a note, as an inner voice of a keyboard texture does: such a note is not left
//! at all, so its line shows no leaving that fits no kind, and it rules no chord out. That holds while other voices
//! sound on. Where the notes state no chord (`states_no_chord`) and every voice rests, nothing holds the chord: a
//! note outside it that enters from that rest, or stops at it, has no chord tone beside it in its line to pass,
//! neighbour or resolve to (Burstein and Straus 2016, pp. 125, 129), so it fits no kind and rules the chord out.
//!
//! A note approached and left by leap is a free anticipation only where it belongs to the next chord (Kostka, Payne and Almén 2023, pp. 186, 209): it is
//! held until the chord changes, and rules the chord out if its line moves on first.
//!
//! A nonchord tone's resolution is judged too: while the chord goes on, the note a nonchord tone moves to must be
//! a member of it, or a nonchord tone itself of a kind its own line shows, judged in its turn (`resolution`).
//! Whether the tone before a nonchord tone may be outside the chord is left open (Kostka, Payne and Almén 2023,
//! pp. 187, 195, against Burstein and Straus 2016, p. 129), so a note that follows another note outside the chord
//! is judged as any other.

use super::record::{self, Resolved, Why};
use super::{Ruled, is_ninth};
use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::{ChordListening, Unresolved};
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::fires;
use crate::pitch::pitch_class;
use crate::rules::chord::contradiction::states_no_chord;
use crate::rules::chord::nonchord_tone::{
    Motion, NonchordKind, NoteLine, crosses_long_rest, motion, pedal_onset,
};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::score::lines::sounds_to_end;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;

/// What a note outside the chord is, as far as its line has been heard.
enum Verdict {
    Explained,
    NotYetShown,
    AwaitsNextChord,
    NoKind(NoKind),
    /// A pedal point above the bass, not yet ended in agreement with a chord (`listener_upper_pedal`).
    PedalPending,
}

/// Why a note outside the chord fits no kind of nonchord tone, as `harmo explain --trace` tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoKind {
    /// Its line approaches and leaves it in a way no kind has.
    Leaving,
    /// It makes a nonchord tone of a kind, but the note it moves to, at the slice and note given, is neither a
    /// member of the chord nor a nonchord tone of a kind its own line shows.
    Resolution(NonchordKind, (usize, usize)),
    /// It stops where every voice rests, in notes that state no chord.
    StopsAtRest,
    /// It enters after a rest of every voice, in notes that state no chord.
    EntersFromRest,
    /// It was taken as a free anticipation, and its line moved on before the chord changed.
    AnticipationMovedOn,
    /// It was held as a pedal point above the bass, and its line left it before a chord agreed with it again.
    PedalLeft,
    /// It would be a nonchord tone of the kind given, but it is the bass, struck under other notes on a strong beat
    /// while fewer than two members of the chord are held over it (`Alternative::StruckBass`).
    StruckBass(NonchordKind),
    /// It would be an anticipation, free where its line leaps on, but it comes where the chord begins, or on a beat
    /// no weaker than the note its line moves to (`Alternative::AnticipationTimed`).
    AnticipationAccented { free: bool, at_start: bool },
    /// It is struck under the chord and its line stops on it (`Alternative::StopHeldOnly`).
    StruckAndStops,
    /// It makes a nonchord tone of a kind, and moves to the note at the slice and note given, a nonchord tone
    /// itself, in no figure the sources name, or on a stronger beat than that note (`listener_resolve_in_chord` 2).
    Figure(NonchordKind, (usize, usize)),
    /// Its chord gave way before its line resolved it, where the sources place the resolution of its kind within
    /// the chord, or its leaving, heard where the next chord begins, fits no kind (`listener_resolve_in_chord`).
    Unresolved(Option<NonchordKind>),
}

/// Tells the trace of the note outside the chord, struck at slice `onset`, that rules the chord out, and why.
fn ruled_by(context: &ChordSliceContext, (onset, note): (usize, SliceNote), why: NoKind) {
    if crate::engine::search::listener::trace::is_on() {
        let line =
            NoteLine::heard_by_listener(context.slices, onset, &note, context.slice.start + LOOK_AHEAD);
        let culprit = crate::engine::search::listener::trace::Culprit {
            onset,
            note,
            approach: line.approach(),
            departure: line.departure(),
            why,
        };
        crate::engine::search::listener::trace::culprit(culprit);
    }
}

/// Judges the notes outside the context's chord whose kind was not yet shown before its slice, and returns
/// those still not shown.
pub fn carried(context: &ChordSliceContext, before: &ChordListening) -> Result<Vec<Unresolved>, Ruled> {
    let until = context.slice.start + LOOK_AHEAD;
    let mut kept = Vec::new();
    for unresolved in before.unresolved() {
        let note = context.slices[unresolved.onset].notes[unresolved.note];
        let line = NoteLine::heard_by_listener(context.slices, unresolved.onset, &note, until);
        let moved_on = line.next_at.is_some_and(|(slice, _)| slice <= context.index);
        let verdict = match unresolved.awaits_next_chord {
            true if moved_on => {
                if fires::is_on() && line.departure() == Motion::Same {
                    fires::print_chord("anticipation_unanswered", context.slice.start, context.chord);
                }
                Verdict::NoKind(NoKind::AnticipationMovedOn)
            }
            true => Verdict::AwaitsNextChord,
            false => verdict(context, (unresolved.onset, &line), unresolved.held_into_chord),
        };
        let culprit = (unresolved.onset, note);
        match verdict {
            Verdict::NoKind(_) if no_kind_rules_nothing() => {}
            Verdict::NoKind(why) if unresolved.awaits_next_chord => {
                ruled_by(context, culprit, why);
                return Err(Ruled::UnansweredAnticipation);
            }
            Verdict::NoKind(why) => {
                ruled_by(context, culprit, why);
                return Err(Ruled::NoKind);
            }
            Verdict::AwaitsNextChord if moved_on && no_kind_rules_nothing() => {}
            Verdict::AwaitsNextChord if moved_on => {
                ruled_by(context, culprit, NoKind::AnticipationMovedOn);
                return Err(Ruled::UnansweredAnticipation);
            }
            Verdict::Explained => {}
            Verdict::NotYetShown => kept.push(Unresolved { pedal: false, ..unresolved }),
            Verdict::PedalPending => kept.push(Unresolved { pedal: true, ..unresolved }),
            Verdict::AwaitsNextChord => kept.push(Unresolved { awaits_next_chord: true, ..unresolved }),
        }
    }
    Ok(kept)
}

/// Reports whether a chord, `chord`, may begin at slice `index` after a history whose chord held `before`, by the
/// pedal points above the bass it held as not yet ended (`listener_upper_pedal`): one whose line leaves it at this
/// slice ends without any chord agreeing with it, when a pedal "finally ends up as a chord tone when the harmony is
/// once more in agreement with it" (Kostka, Payne and Almén 2023, p. 210), so it fits no kind under the chord before,
/// which that history cannot have held. With `listener_upper_pedal` at 2, the chord beginning there agrees with it
/// where it has the pedal's pitch class. A note whose line shows another kind, by which it would stand under the chord
/// before, is no pedal that must end so: the next chord does not judge how the kinds of the chord before resolve.
pub fn ends_pedals(slices: &[Slice], index: usize, before: &ChordListening, chord: Chord) -> bool {
    if !is_on(Alternative::UpperPedalEnds) && !is_on(Alternative::BassPedalEnds) {
        return true;
    }
    let until = slices[index].start + LOOK_AHEAD;
    let left = before.unresolved().filter(|unresolved| unresolved.pedal).any(|pending| {
        let note = slices[pending.onset].notes[pending.note];
        let line = NoteLine::heard_by_listener(slices, pending.onset, &note, until);
        let Some((slice, next)) = line.next_at else { return false };
        let class = note.midi.rem_euclid(12);
        let agrees = chord.members().any(|tpc| i32::from(pitch_class(tpc)) == class);
        let other_kind = line.kind(pending.held_into_chord, false).is_some()
            || matches!(
                (line.approach(), line.departure()),
                (Motion::Silence, Motion::Step(_)) | (_, Motion::Silence)
            );
        let is_bass = slices[pending.onset].bass().is_some_and(|bass| bass.midi == note.midi);
        let ends_at_change = if is_bass { true } else { is_on(Alternative::UpperPedalEndsAtChange) };
        slice <= index
            && slices[slice].notes[next].midi.rem_euclid(12) != class
            && !other_kind
            && !(ends_at_change && agrees)
    });
    if left && fires::is_on() {
        fires::print("upper_pedal_change", slices[index].start, slices[index].start, None);
    }
    !left
}

/// Reports whether a chord, `chord` begun at slice `start`, may give way at slice `index` after a history whose
/// chord held `before`, by the notes outside it whose kind was not yet shown (decision 10, with
/// `listener_resolve_in_chord`). The kinds are defined by the chord tones beside them, and the sources place the
/// resolution of four of them inside the chord they embellish: the neighbor tone embellishes "a single tone, which
/// is heard both before and after the neighbor" (Kostka, Payne and Almén 2023, p. 195), and "departs from a chord
/// tone by step and returns to the same tone" (Burstein and Straus 2016, p. 129); at a suspension "the bass will
/// sometimes move on to another chord tone at the same time as the suspension resolves" (KPA p. 196), the chord
/// going on; and an accented embellishment means "the complete harmony might appear only when the embellishment
/// resolves to the chord tone" (B&S p. 285), as the appoggiatura and retardation do. So a chord does not give way
/// while such a note of it, a neighbor tone, suspension, retardation or appoggiatura, or a note entering after
/// silence and left by step, has not resolved: its line moving after the next chord's first slice, or at it where
/// the note is a suspension or retardation or accented (`owes`), it fits no kind under the chord. Nor does it while a note of it whose leaving, now heard, fits no kind at all is
/// pending. The other kinds may reach into the next chord: the tones a passing tone connects "may belong either to
/// the same or to different chords" (KPA p. 187), the escape tone leaps to the next chord's tone at a cadence
/// (p. 207), and an anticipation, a free anticipation and a pedal point are answered by the chords after. With
/// `listener_resolve_in_chord` at 2, a passing tone reached from another note outside the chord within it is a run
/// of passing tones, which fills a gap between two tones (p. 187), and the chord does not give way before it
/// reaches a member. A note whose leaving lies past the look-ahead still is not judged.
pub fn ends_resolved(
    slices: &[Slice],
    index: usize,
    before: &ChordListening,
    (chord, start): (Chord, usize),
) -> bool {
    if !is_on(Alternative::ResolveInChord) {
        return true;
    }
    let owed = owed(slices, index, before, (chord, start));
    if owed.is_some() && fires::is_on() {
        fires::print("resolve_in_chord", slices[index].start, slices[index].start, None);
    }
    owed.is_none()
}

/// Returns the note outside a chord, `chord` begun at slice `start`, that owes a resolution within it where the next
/// chord would begin at slice `index` (`ends_resolved`), as the trace tells it, with its kind, if its line shows one.
pub fn owed(
    slices: &[Slice],
    index: usize,
    before: &ChordListening,
    (chord, start): (Chord, usize),
) -> Option<crate::engine::search::listener::trace::Culprit> {
    let until = slices[index].start + LOOK_AHEAD;
    let pending = before.unresolved().filter(|pending| !pending.awaits_next_chord && !pending.pedal);
    pending.into_iter().find_map(|pending| {
        let note = slices[pending.onset].notes[pending.note];
        if is_upper_pedal(slices, pending.onset, &note) {
            return None;
        }
        let line = NoteLine::heard_by_listener(slices, pending.onset, &note, until);
        let kind = line.kind(pending.held_into_chord, false);
        owes(slices, (pending.onset, &line), kind, (chord, start, index)).then_some(
            crate::engine::search::listener::trace::Culprit {
                onset: pending.onset,
                note,
                approach: line.approach(),
                departure: line.departure(),
                why: NoKind::Unresolved(kind),
            },
        )
    })
}

/// Reports whether a note outside a chord, struck at slice `onset` and pending where the chord, `chord` begun at
/// slice `start`, gives way at slice `index`, owes a resolution within it (`ends_resolved`). A suspension or
/// retardation always does: "the bass will sometimes move on to another chord tone at the same time as the
/// suspension resolves" (KPA p. 196), the chord going on. So does an accented neighbor tone or appoggiatura, struck
/// on a stronger beat than the note it moves to, since "the complete harmony might appear only when the embellishment
/// resolves to the chord tone" (B&S p. 285). An unaccented one may resolve where the next chord begins: the neighbor
/// tone's own tone is "heard both before and after the neighbor" (KPA p. 195), whatever chord sounds under its
/// return, and B&S's incomplete neighbor is "approached by leap and left by step" (p. 133). Its line must move there,
/// at the next chord's first slice; a line that moves later has not resolved it.
fn owes(
    slices: &[Slice],
    (onset, line): (usize, &NoteLine),
    kind: Option<NonchordKind>,
    (chord, start, index): (Chord, usize, usize),
) -> bool {
    use NonchordKind::{Appoggiatura, NeighboringTone, PassingTone, Retardation, Suspension};
    let resolves_unaccented_at_change = || match line.next_at {
        Some((slice, next)) if slice == index => {
            let level = if line.held { slices[start].metric_level } else { line.note().onset_level };
            level <= slices[slice].notes[next].onset_level
        }
        _ => false,
    };
    match kind {
        Some(Suspension | Retardation) => true,
        Some(NeighboringTone | Appoggiatura) => !resolves_unaccented_at_change(),
        Some(PassingTone) => {
            is_on(Alternative::ResolveToMember) && from_outside(slices, (onset, line), (chord, start))
        }
        Some(_) => false,
        None => match (line.approach(), line.departure()) {
            (_, Motion::Beyond | Motion::Silence) | (Motion::Leap(_), Motion::Leap(_)) => false,
            (Motion::Silence, Motion::Step(_)) => !resolves_unaccented_at_change(),
            _ => true,
        },
    }
}

/// Reports whether the note of a line struck at slice `onset` is reached from a note outside the chord, `chord`
/// begun at slice `start`, that sounded within it, its ninth (`is_ninth`) counting as a member.
fn from_outside(slices: &[Slice], (onset, line): (usize, &NoteLine), (chord, start): (Chord, usize)) -> bool {
    let note = line.note();
    match crate::score::lines::previous_in_line(slices, onset, &note) {
        crate::score::lines::Adjacent::Note { slice, index } => {
            let previous = slices[slice].notes[index];
            let is_member =
                chord.member_index_enharmonic(previous.tpc).is_some() || is_ninth(chord, previous.tpc);
            slice >= start && !is_member
        }
        _ => false,
    }
}

/// Judges the notes outside the context's chord that its slice brings: every note sounding where the segment
/// opens, and the notes struck later. Returns those whose kind is not yet shown.
pub fn struck(context: &ChordSliceContext) -> Result<Vec<Unresolved>, Ruled> {
    let mut kept = Vec::new();
    let notes = context.slice.notes.iter().enumerate();
    let judged = notes.filter(|(_, note)| context.is_opening || note.attacked);
    let outside = judged.filter(|(_, note)| context.chord.member_index_enharmonic(note.tpc).is_none());
    for (index, note) in outside {
        if is_ninth(context.chord, note.tpc) && !is_on(Alternative::NinthLeft) {
            record::note(|| record::Event::Note {
                at: context.index,
                onset: context.index,
                midi: note.midi,
                line: (note.part, note.voice),
                why: Why::Ninth,
            });
            fired_at_ninth(context, note);
            continue;
        }
        if !context.is_opening && enters_from_general_rest(context.slices, context.index) {
            if no_kind_rules_nothing() {
                continue;
            }
            fired_at_rest(context);
            ruled_by(context, (context.index, *note), NoKind::EntersFromRest);
            return Err(Ruled::NoKind);
        }
        let line = heard(context, note);
        let held_into_chord = context.is_opening && line.held;
        let unresolved = Unresolved {
            onset: context.index,
            note: index,
            held_into_chord,
            awaits_next_chord: false,
            pedal: false,
        };
        match verdict(context, (context.index, &line), held_into_chord) {
            Verdict::NoKind(_) if no_kind_rules_nothing() => {}
            Verdict::NoKind(why) => {
                ruled_by(context, (context.index, *note), why);
                return Err(Ruled::NoKind);
            }
            Verdict::Explained => {}
            Verdict::NotYetShown => kept.push(unresolved),
            Verdict::PedalPending => kept.push(Unresolved { pedal: true, ..unresolved }),
            Verdict::AwaitsNextChord => kept.push(Unresolved { awaits_next_chord: true, ..unresolved }),
        }
    }
    Ok(kept)
}

/// Returns the line of a note struck at the context's slice, as far as the look-ahead (`NoteLine::heard_by_listener`).
fn heard(context: &ChordSliceContext, note: &SliceNote) -> NoteLine {
    NoteLine::heard_by_listener(context.slices, context.index, note, context.slice.start + LOOK_AHEAD)
}

/// Reports whether the trial of decision 10's alternative is on, under which a note whose leaving fits no kind
/// rules no chord out.
fn no_kind_rules_nothing() -> bool {
    is_on(Alternative::NoKindRulesNothing)
}

/// Judges a note outside the context's chord, struck at slice `onset`, by its line as heard so far. The bass
/// held under the chord, which began as a member of the chord before, is a pedal point however its line
/// strikes it, since a pedal "may be struck again" and "may also contain rests" (Kostka, Payne and Almén
/// 2023, pp. 210–211), of any length. So is a note above it whose pitch class its line has sounded on, held or struck again, from a
/// slice where the notes sounded a whole major or minor triad that has it as a member: pedal points "occasionally
/// occur in parts other than the bass, in which case they are referred to as inverted pedal points" (p. 211).
fn verdict(context: &ChordSliceContext, (onset, line): (usize, &NoteLine), held_into_chord: bool) -> Verdict {
    let (verdict, why) = judged(context, (onset, line), held_into_chord);
    let note = line.note();
    let at = context.index;
    if fires::is_on() && matches!(verdict, Verdict::NoKind(_)) {
        fired_at_pedal_or_ninth(context, onset, &note);
    }
    record::note(|| record::Event::Note { at, onset, midi: note.midi, line: (note.part, note.voice), why });
    verdict
}

/// Judges a note outside the context's chord as `verdict` does, with why it is let stand (`record::Why`).
fn judged(
    context: &ChordSliceContext,
    (onset, line): (usize, &NoteLine),
    held_into_chord: bool,
) -> (Verdict, Why) {
    let pitch_class = line.note().midi.rem_euclid(12);
    let is_pedal_bass = context
        .held_bass
        .is_some_and(|held| held.began_as_chord_tone && held.midi.rem_euclid(12) == pitch_class);
    let is_bass = context.slices[onset].bass().is_some_and(|bass| bass.midi == line.note().midi);
    if !is_bass
        && is_on(Alternative::NinthLeft)
        && is_ninth(context.chord, line.note().tpc)
        && let Some(verdict) = ninth_left(context, line)
    {
        return (verdict, Why::Ninth);
    }
    let above_bass_only = is_bass && is_on(Alternative::UpperPedalAboveBass);
    let is_upper = !above_bass_only && is_upper_pedal(context.slices, onset, &line.note());
    let began_as_chord_tone = is_upper || is_pedal_bass;
    let mut pedal_left = false;
    if began_as_chord_tone && is_bass {
        if fires::is_on() && crosses_long_rest(context.slices, onset, &line.note()) {
            fires::print("pedal_rest", context.slice.start, context.slice.start, None);
        }
        let why = if is_pedal_bass { Why::PedalBass } else { Why::UpperPedal };
        if !is_on(Alternative::BassPedalEnds) {
            return (Verdict::Explained, why);
        }
        // A bass pedal left before it ends in agreement is no pedal; the note is judged as any other below.
        match pedal_end(context, line) {
            Verdict::NoKind(_) => pedal_left = true,
            verdict => return (verdict, why),
        }
    }
    if let Some(kind) = line.kind(held_into_chord, began_as_chord_tone && !pedal_left) {
        if let Some(why) = barred(context, (onset, line), held_into_chord, kind) {
            return (Verdict::NoKind(why), Why::NoKind);
        }
        if kind == NonchordKind::Anticipation && is_on(Alternative::AnticipationAwaits) {
            return (Verdict::AwaitsNextChord, Why::Kind(kind, Resolved::Unjudged));
        }
        if kind == NonchordKind::PedalPoint
            && fires::is_on()
            && crosses_long_rest(context.slices, onset, &line.note())
        {
            fires::print("pedal_rest", context.slice.start, context.slice.start, None);
        }
        let upper = kind == NonchordKind::PedalPoint && !is_pedal_bass;
        match upper && is_on(Alternative::UpperPedalEnds) {
            // A pedal left before it ends in agreement is no pedal; the note is judged as any other below.
            true => match pedal_end(context, line) {
                Verdict::NoKind(_) => pedal_left = true,
                verdict => return (verdict, Why::UpperPedal),
            },
            false => {
                let (verdict, resolved) = resolution(context, line, kind);
                let why = if upper { Why::UpperPedal } else { Why::Kind(kind, resolved) };
                return (verdict, why);
            }
        }
    }
    if sounds_to_end(context.slices, onset, &line.note()) {
        return (Verdict::NotYetShown, Why::NotShown);
    }
    match (line.approach(), line.departure()) {
        (Motion::Leap(_), Motion::Leap(_)) => match anticipation_accented(context, (onset, line), true) {
            Some(why) => (Verdict::NoKind(why), Why::NoKind),
            None => (Verdict::AwaitsNextChord, Why::FreeAnticipation),
        },
        (Motion::Silence, Motion::Step(_))
            if struck_bass_accented(context, (onset, line), held_into_chord) =>
        {
            (Verdict::NoKind(NoKind::StruckBass(NonchordKind::Appoggiatura)), Why::NoKind)
        }
        (Motion::Silence, Motion::Step(_)) => {
            let (verdict, resolved) = resolution(context, line, NonchordKind::Appoggiatura);
            (verdict, Why::AfterRest(resolved))
        }
        (_, Motion::Silence) if stops_at_general_rest(context.slices, onset, &line.note()) => {
            fired_at_rest(context);
            (Verdict::NoKind(NoKind::StopsAtRest), Why::NoKind)
        }
        (_, Motion::Silence) if is_on(Alternative::StopHeldOnly) && !held_into_chord => {
            if fires::is_on() {
                fires::print_chord("stop_struck", context.slice.start, context.chord);
            }
            (Verdict::NoKind(NoKind::StruckAndStops), Why::NoKind)
        }
        (_, Motion::Silence) => (Verdict::Explained, Why::LineStops),
        (_, Motion::Beyond) => (Verdict::NotYetShown, Why::NotShown),
        (Motion::Silence, Motion::Leap(_)) if is_on(Alternative::GroupAfterRest) => {
            let verdict = left_by_leap_after_silence(context, (onset, line));
            let why = if matches!(verdict, Verdict::NoKind(_)) { Why::NoKind } else { Why::GroupAfterRest };
            (verdict, why)
        }
        _ if pedal_left => {
            if fires::is_on() {
                fires::print("upper_pedal", context.slice.start, context.slice.start, None);
            }
            (Verdict::NoKind(NoKind::PedalLeft), Why::NoKind)
        }
        _ => (Verdict::NoKind(NoKind::Leaving), Why::NoKind),
    }
}

/// Returns why a note outside the chord whose line shows `kind` is of no kind there after all, by the trial
/// conditions on where a kind may come: a bass struck on a strong beat is no neighbor tone, appoggiatura, escape
/// tone or incomplete neighbor (`struck_bass_accented`), and an anticipation comes on a weak beat after its chord
/// has begun (`anticipation_accented`).
fn barred(
    context: &ChordSliceContext,
    (onset, line): (usize, &NoteLine),
    held_into_chord: bool,
    kind: NonchordKind,
) -> Option<NoKind> {
    use NonchordKind::{Anticipation, Appoggiatura, EscapeTone, IncompleteNeighbor, NeighboringTone};
    match kind {
        NeighboringTone | Appoggiatura | EscapeTone | IncompleteNeighbor
            if struck_bass_accented(context, (onset, line), held_into_chord) =>
        {
            Some(NoKind::StruckBass(kind))
        }
        Anticipation => anticipation_accented(context, (onset, line), false),
        _ => None,
    }
}

/// Reports whether a note is the bass struck at slice `onset` under other notes, on a half-bar or downbeat (on any
/// beat with `Alternative::StruckBassBeat`), while fewer than two members of the chord are held over it, with
/// `Alternative::StruckBass` on. "Sometimes an embellishing tone is found in the bass while the upper voices remain
/// stationary" (Burstein and Straus 2016, p. 288); a bass struck with the upper voices on a strong beat is heard as
/// beginning a chord: "the I chord begins as soon as the tonic note is reached in the bass" (Kostka, Payne and Almén
/// 2023, p. 198), and the notes held over it are "suspensions and retardations, rather than analyzing the bass note
/// as a pedal point or as an anticipation" (p. 211); a bass neighbor is heard as a chord of its own (B&S p. 191).
fn struck_bass_accented(
    context: &ChordSliceContext,
    (onset, line): (usize, &NoteLine),
    held_into_chord: bool,
) -> bool {
    if !is_on(Alternative::StruckBass) || held_into_chord || !line.note().attacked {
        return false;
    }
    let slice = &context.slices[onset];
    let is_bass = slice.bass().is_some_and(|bass| bass.midi == line.note().midi);
    let level = if is_on(Alternative::StruckBassBeat) { 2 } else { 3 };
    let held_members = (slice.notes.iter())
        .filter(|note| !note.attacked && context.chord.member_index_enharmonic(note.tpc).is_some())
        .count();
    let fired = is_bass
        && slice.notes.len() > 1
        && !slice.is_single_line()
        && slice.metric_level >= level
        && held_members < 2;
    if fired && fires::is_on() {
        fires::print_chord("struck_bass", context.slice.start, context.chord);
    }
    fired
}

/// Returns why a note taken as an anticipation, `free` where its line leaps on, is none, with
/// `Alternative::AnticipationTimed` on: it is struck where the chord begins, or on a beat no weaker than the note
/// its line moves to. An anticipation anticipates a chord "while the F/A/C chord is still sounding" (Kostka, Payne
/// and Almén 2023, p. 208), "an unaccented non-chord tone" (Burstein and Straus 2016, p. 133) that "must come on a
/// weaker beat or part of the beat than the tone it anticipates" (Aldwell, Schachter and Cadwallader 2019, p. 402).
fn anticipation_accented(
    context: &ChordSliceContext,
    (onset, line): (usize, &NoteLine),
    free: bool,
) -> Option<NoKind> {
    if !is_on(Alternative::AnticipationTimed) {
        return None;
    }
    if goes_on_an_octave_away(context.slices, line) {
        if fires::is_on() {
            fires::print_chord("anticipation_octave", context.slice.start, context.chord);
        }
        return None;
    }
    let at_start = context.is_opening && onset == context.index && line.note().attacked;
    let accented = line
        .next_at
        .is_some_and(|(next, _)| context.slices[onset].metric_level >= context.slices[next].metric_level);
    let why = (at_start || accented).then_some(NoKind::AnticipationAccented { free, at_start });
    if why.is_some() && fires::is_on() {
        fires::print_chord("anticipation_accented", context.slice.start, context.chord);
    }
    why
}

/// Reports whether a note's line moves next to the note's own pitch class in another octave: the line goes on in
/// the note struck, as a pitch class struck again in any octave goes on (decision 10), and the note anticipates
/// nothing. An octave-displaced line, as B♭5–B♭4–A5–A4–G5 over a dominant seventh in Mozart's K. 398, m. 65, moves
/// by step from pitch class to pitch class.
fn goes_on_an_octave_away(slices: &[Slice], line: &NoteLine) -> bool {
    let note = line.note();
    line.next_at.is_some_and(|(slice, index)| {
        let next = slices[slice].notes[index];
        next.midi != note.midi && (next.midi - note.midi).rem_euclid(12) == 0
    })
}

/// Judges a pedal point above the bass by its end, with `listener_upper_pedal`: a pedal "finally ends up as a
/// chord tone when the harmony is once more in agreement with it" (Kostka, Payne and Almén 2023, p. 210), and is
/// "sustained ... as the chords around it change" (Burstein and Straus 2016, p. 285; Aldwell, Schachter and
/// Cadwallader 2019, p. 406). So its kind is not yet shown until its line leaves its pitch class, and a line that
/// leaves it while the chord that lacks it goes on shows no pedal: the note is then judged as any other (`judged`).
/// Struck again at its pitch class, in any octave,
/// it goes on in the note struck, judged in its turn; a line that stops on it shows no leaving (decision 10).
fn pedal_end(context: &ChordSliceContext, line: &NoteLine) -> Verdict {
    let pitch_class = line.note().midi.rem_euclid(12);
    match line.next_at {
        None if line.goes_on_beyond() => Verdict::PedalPending,
        None => Verdict::Explained,
        Some((slice, index)) if context.slices[slice].notes[index].midi.rem_euclid(12) == pitch_class => {
            Verdict::Explained
        }
        Some((slice, _)) if slice > context.index => Verdict::PedalPending,
        Some(_) => Verdict::NoKind(NoKind::PedalLeft),
    }
}

/// Judges a seventh chord's ninth above the bass by how its line leaves it, with `listener_ninth_left`: "the 9th of
/// the chord often can be analyzed as an NCT and usually disappears before the chord resolves", resolving down a
/// step or "arpeggiated down to the 7th or to some other chord member" (Kostka, Payne and Almén 2023, pp. 426–427).
/// So a ninth left down by step or by leap to a member is heard as a member, one struck again goes on in the note
/// struck, and one whose leaving is not yet heard is of a kind not yet shown. Any other leaving returns `None`:
/// the ninth is then judged as any other note outside the chord.
fn ninth_left(context: &ChordSliceContext, line: &NoteLine) -> Option<Verdict> {
    let Some((slice, index)) = line.next_at else {
        return line.goes_on_beyond().then_some(Verdict::NotYetShown);
    };
    if slice > context.index {
        return Some(Verdict::NotYetShown);
    }
    let next = context.slices[slice].notes[index];
    let to_member = context.chord.member_index_enharmonic(next.tpc).is_some();
    match motion(&line.note(), &next) {
        Motion::Same | Motion::Step(-1) => Some(Verdict::Explained),
        Motion::Leap(-1) if to_member => Some(Verdict::Explained),
        _ => None,
    }
}

/// Judges a note outside the chord that enters after silence in its line and is left by leap. Its approach is not
/// heard, so it is judged by its leaving, as a note entering after silence and left by step is taken as an
/// appoggiatura. The neighbor group "embellishes a single pitch by sounding its upper and lower neighbors in
/// succession" (Kostka, Payne and Almén 2023, pp. 207, 217): where the note and the note it leaps to are the two
/// neighbours of a member of the chord sounding in another voice as the note enters, the other neighbour no member,
/// the note is the first tone of a group about that pitch, once the line comes to it. Until the line's note after
/// the leap is heard, or where it lies past the look-ahead, the note's kind is not yet shown.
fn left_by_leap_after_silence(context: &ChordSliceContext, (onset, line): (usize, &NoteLine)) -> Verdict {
    let note = |(slice, index): (usize, usize)| context.slices[slice].notes[index];
    let is_member = |note: SliceNote| context.chord.member_index_enharmonic(note.tpc).is_some();
    let struck = line.note();
    let between = |member: &SliceNote| {
        let above = (member.midi - struck.midi).rem_euclid(12);
        let midi = struck.midi + if above <= 6 { above } else { above - 12 };
        SliceNote { midi, ..*member }
    };
    let sounding =
        context.slices[onset].notes.iter().filter(|other| is_member(**other) && other.midi != struck.midi);
    let pitch = sounding.map(between).find(|pitch| line.neighbours(pitch));
    let verdict = match (pitch, line.next_at, line.after_next_at) {
        (Some(pitch), Some(other), next) if !is_member(note(other)) => match next {
            None if line.goes_on_beyond() => Verdict::NotYetShown,
            Some((slice, _)) if slice > context.index => Verdict::NotYetShown,
            Some(next) if note(next).midi == pitch.midi => Verdict::Explained,
            _ => Verdict::NoKind(NoKind::Leaving),
        },
        _ => Verdict::NoKind(NoKind::Leaving),
    };
    if fires::is_on() && !matches!(verdict, Verdict::NoKind(_)) {
        fires::print("group_after_rest", context.slice.start, context.slice.start, None);
    }
    verdict
}

/// Judges a note outside the context's chord whose line makes a nonchord tone of `kind` by the note it moves to.
/// While the chord goes on, that note must be a member of it, or a nonchord tone itself: an embellishing tone
/// "resolves to the chord tone" (Burstein and Straus 2016, p. 285), and "the antecedent and consequent note of
/// each nonchord tone must be consonant (chord tones)" (Condit-Schultz et al. 2018, p. 68, rule 1), but Kostka,
/// Payne and Almén say the tones a passing tone connects "might be NCTs themselves" (2023, p. 187), and name
/// figures of nonchord tones in succession, two passing tones filling a fourth (p. 187) and the neighbor group,
/// "a combination of two NCTs in succession" (p. 207). So the note a nonchord tone moves to may be a nonchord tone of
/// any kind its own line shows, which is judged in its turn; a note of no kind rules the chord out. Where the
/// tone is left by leap, the note it leaps to must be a member: a leap within a chord is an arpeggiation, "a
/// movement from one tone to another, with both tones belonging to the same chord" (KPA p. 189), or a chord skip,
/// a leap "from one chord tone to another" (B&S pp. 99, 125), and the neighbor group (KPA p. 207) is the only
/// figure that leaps from one nonchord tone to another. So a leap to a note outside the chord leaves the chord
/// going on only where the line comes back by step on the note after, as the neighbor group does, and as a
/// compound melody "leaping back and forth from one implied voice to the next" does (Caplin 2024, p. 26, note 86).
/// A note that
/// moves on after the chord has changed is not judged by it, nor are the kinds whose resolution is no next note
/// of the chord: the pedal point, the neighbor group, the anticipation and the embellished suspension.
fn resolution(context: &ChordSliceContext, line: &NoteLine, kind: NonchordKind) -> (Verdict, Resolved) {
    use NonchordKind::{Anticipation, EmbellishedSuspension, NeighborGroup, PedalPoint};
    if matches!(kind, PedalPoint | NeighborGroup | Anticipation | EmbellishedSuspension) {
        return (Verdict::Explained, Resolved::Unjudged);
    }
    let Some((slice, index)) = line.next_at else { return (Verdict::Explained, Resolved::Unjudged) };
    if slice > context.index {
        return (Verdict::NotYetShown, Resolved::Pending);
    }
    let next = context.slices[slice].notes[index];
    let is_ninth = is_ninth(context.chord, next.tpc);
    let verdict = match moved_to(context, line, (slice, &next), is_ninth) {
        (Verdict::NoKind(_), _) => {
            (Verdict::NoKind(NoKind::Resolution(kind, (slice, index))), Resolved::NoKind)
        }
        (Verdict::Explained, Resolved::ToNonchord) if !names_figure(context, line, kind, (slice, &next)) => {
            if fires::is_on() {
                fires::print("resolve_figure", context.slice.start, context.slice.start, None);
            }
            (Verdict::NoKind(NoKind::Figure(kind, (slice, index))), Resolved::NoKind)
        }
        verdict => verdict,
    };
    if is_ninth
        && fires::is_on()
        && !matches!(moved_to(context, line, (slice, &next), false).0, Verdict::Explained)
    {
        fires::print("ninth", context.slice.start, context.slice.start, None);
    }
    verdict
}

/// Judges a nonchord tone by the note it moves to, struck at slice `slice`, which is a member of the chord or
/// its ninth where `is_ninth`, or else a member or outside it.
fn moved_to(
    context: &ChordSliceContext,
    line: &NoteLine,
    (slice, next): (usize, &SliceNote),
    is_ninth: bool,
) -> (Verdict, Resolved) {
    let is_member = is_ninth || context.chord.member_index_enharmonic(next.tpc).is_some();
    if !matches!(motion(&line.note(), next), Motion::Leap(_)) {
        return match (is_member, is_member || is_embellishing(context.slices, slice, next)) {
            (true, _) => (Verdict::Explained, Resolved::Member),
            (false, true) => (Verdict::Explained, Resolved::ToNonchord),
            (false, false) => (Verdict::NoKind(NoKind::Leaving), Resolved::NoKind),
        };
    }
    match (is_member, line.after_next_at) {
        (true, _) => (Verdict::Explained, Resolved::Member),
        (false, Some((later, _))) if later > context.index => (Verdict::NotYetShown, Resolved::Pending),
        (false, Some(_)) if line.comes_back_by_step() => (Verdict::Explained, Resolved::LeapBack),
        (false, None) if line.goes_on_beyond() => (Verdict::NotYetShown, Resolved::Pending),
        _ => (Verdict::NoKind(NoKind::Leaving), Resolved::NoKind),
    }
}

/// Reports whether a nonchord tone of `kind` that moves by step, while the chord goes on, to a note outside the
/// chord struck at slice `slice` makes a figure the sources name (with `listener_resolve_in_chord` at 2; at other
/// values, any kind the note's own line shows will do). The sources let a nonchord tone move to another only in
/// named figures: a passing tone to another passing tone going on, "the two tones it connects ... might be NCTs
/// themselves" (Kostka, Payne and Almén 2023, p. 187), and the neighbor group, "a combination of two NCTs in
/// succession" (p. 207), which is judged as a figure of its own; and an anticipation, whose own goal is the next
/// chord (p. 208). Otherwise "the antecedent and consequent note of each non-chord tone must be consonant (chord
/// tones)" and "a decorative tone cannot decorate another decorative tone" (Condit-Schultz et al. 2018, pp. 68–69),
/// as the neighbor tone returns "to the same tone" (Burstein and Straus 2016, p. 129). An accented tone, struck on a
/// beat stronger than the note it moves to, or held into the chord on one, "resolves to the chord tone" (B&S
/// p. 285) in any figure.
fn names_figure(
    context: &ChordSliceContext,
    line: &NoteLine,
    kind: NonchordKind,
    (slice, next): (usize, &SliceNote),
) -> bool {
    if !is_on(Alternative::ResolveToMember) {
        return true;
    }
    let level = match line.held {
        true => context.slices[context.start].metric_level,
        false => line.note().onset_level,
    };
    let accented = level >= 2 && level > next.onset_level;
    let next_kind = NoteLine::of(context.slices, slice, next).kind(false, false);
    !accented
        && match next_kind {
            Some(NonchordKind::Anticipation) => true,
            Some(NonchordKind::PassingTone) => kind == NonchordKind::PassingTone,
            _ => false,
        }
}

/// Prints where a seventh chord's ninth (`is_ninth`) is taken as no note outside the chord though its line shows no
/// kind of nonchord tone for it, with `HARMO_LISTENER_FIRES` set.
fn fired_at_ninth(context: &ChordSliceContext, note: &SliceNote) {
    if !fires::is_on() {
        return;
    }
    let line = heard(context, note);
    let held_into_chord = context.is_opening && line.held;
    if !matches!(judged(context, (context.index, &line), held_into_chord).0, Verdict::Explained) {
        fires::print("ninth", context.slice.start, context.slice.start, None);
    }
}

/// Reports whether the note a nonchord tone moves to, struck at slice `at`, is a nonchord tone itself, of a kind
/// its own line shows, which is judged in its turn.
fn is_embellishing(slices: &[Slice], at: usize, next: &SliceNote) -> bool {
    NoteLine::of(slices, at, next).kind(false, false).is_some()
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

/// Prints where a note that rules the chord out would be let stand without `listener_ninth_left` (a ninth), without
/// the bass excluded by `listener_upper_pedal` at 3 or 4 (a bass that sounded in an earlier triad), or without
/// `listener_bass_pedal_ends` (the held bass), with `HARMO_LISTENER_FIRES` set.
fn fired_at_pedal_or_ninth(context: &ChordSliceContext, onset: usize, note: &SliceNote) {
    let is_bass = context.slices[onset].bass().is_some_and(|bass| bass.midi == note.midi);
    let pitch_class = note.midi.rem_euclid(12);
    let is_pedal_bass = context
        .held_bass
        .is_some_and(|held| held.began_as_chord_tone && held.midi.rem_euclid(12) == pitch_class);
    let name = if is_on(Alternative::NinthLeft) && !is_bass && is_ninth(context.chord, note.tpc) {
        "ninth_left"
    } else if is_bass && is_pedal_bass && is_on(Alternative::BassPedalEnds) {
        "bass_pedal_left"
    } else if is_bass
        && is_on(Alternative::UpperPedalAboveBass)
        && is_upper_pedal(context.slices, onset, note)
    {
        "upper_pedal_bass"
    } else {
        return;
    };
    fires::print(name, context.slice.start, context.slice.start, None);
}

/// Prints where a rest of every voice in a bare line rules the chord out, with `HARMO_LISTENER_FIRES` set.
fn fired_at_rest(context: &ChordSliceContext) {
    if fires::is_on() {
        fires::print("line_rest", context.slice.start, context.slice.start, None);
    }
}

/// Reports whether the notes struck at slice `index` follow a rest of every voice, in notes that state no chord.
fn enters_from_general_rest(slices: &[Slice], index: usize) -> bool {
    let after_rest = index.checked_sub(1).is_some_and(|before| slices[before].notes.is_empty());
    after_rest && in_line(slices, index)
}

/// Reports whether the note struck at slice `onset` stops where every voice rests, in notes that state no chord.
fn stops_at_general_rest(slices: &[Slice], onset: usize, note: &SliceNote) -> bool {
    let same = |n: &SliceNote| crate::score::lines::is_same_line(n, note) && n.midi == note.midi;
    let goes_on = |slice: &Slice| slice.notes.iter().any(|n| same(n) && !n.attacked);
    let release = (onset + 1..slices.len()).find(|&i| !goes_on(&slices[i]));
    release.is_some_and(|i| slices[i].notes.is_empty()) && in_line(slices, onset)
}

/// Reports whether the notes about slice `index` state no chord (`states_no_chord`), unless the alternative to
/// decision 10 that lets a bare line rest is on.
fn in_line(slices: &[Slice], index: usize) -> bool {
    !is_on(Alternative::LineRests) && states_no_chord(slices, index)
}
