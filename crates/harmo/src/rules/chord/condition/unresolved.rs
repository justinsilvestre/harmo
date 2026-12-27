//! Notes outside the chord, judged by how their own line leaves them (decision 10 of
//! docs/design/listener-state.md): a note whose leaving fits no kind of nonchord tone is a chord tone, and a
//! chord that lacks it is ruled out ("any note that fails any of these rules must be a chord tone",
//! Condit-Schultz et al. 2018, p. 68). A note whose leaving lies past the look-ahead is held as of a kind not
//! yet shown and judged once its leaving is heard, as is a note that sounds to the last slice heard, since the
//! music after it is not yet heard.
//!
//! The sources class a tone by its approach and name no kind for a line that enters on it, so a note entering after
//! silence and left by step is taken as an appoggiatura. Nor do they
//! name one for a line that stops on a note, as an inner voice of a keyboard texture does: such a note is not left
//! at all, so its line shows no leaving that fits no kind, and it rules no chord out. That holds while other voices
//! sound on. Where the notes state no chord (`states_no_chord`) and every voice rests, nothing holds the chord: a
//! note outside it that enters from that rest, or stops at it, has no chord tone beside it in its line to pass,
//! neighbour or resolve to (Burstein and Straus 2016, pp. 125, 129), so it fits no kind and rules the chord out.
//!
//! A note approached and left by leap is a free anticipation only where it belongs to the next chord (Kostka, Payne and Almén 2023, pp. 186, 209): it is
//! held until the chord changes, and rules the chord out if its line moves on first. One that resolves by step in a voice
//! its line implies is none (`resolves_in_implied_voice`).
//!
//! Whether the tones before and after a nonchord tone may be outside the chord is left open (Kostka, Payne and Almén 2023,
//! pp. 187, 195, 207, against Burstein and Straus 2016, p. 129), so a note that follows or leads to another note outside
//! the chord is judged as any other.

use super::record::{self, Why};
use super::{RuledBy, is_ninth};
use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::{ChordListening, Unresolved};
use crate::engine::decision::fails;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::search::listener::fires;
use crate::pitch::pitch_class;
use crate::rules::chord::contradiction::states_no_chord;
use crate::rules::chord::nonchord_tone::{
    Motion, NonchordKind, NoteLine, crosses_long_rest, motion, pedal_begun,
};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::rules::grounds::{HeardNote, HeardNotes, NoteInLine};
use crate::score::lines::{is_same_line, sounds_to_end};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;
use std::sync::{Arc, Mutex};

/// How a pedal point began as a chord tone: in a triad that sounded whole while its line sounded its pitch class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PedalBegan {
    /// The note of the line from which on it has sounded no other pitch class, across rests. The notes between are not given.
    pub since: HeardNote,
    pub triad: HeardNotes,
}

impl PedalBegan {
    pub fn notes(&self) -> impl Iterator<Item = HeardNote> + '_ {
        [self.since].into_iter().chain(self.triad.iter())
    }
}

/// Why a note fits no kind, with what `NoteOutside` tells of it besides its line.
struct Unfit {
    why: NoKind,
    began_in: Option<PedalBegan>,
    below: Option<HeardNote>,
}

impl Unfit {
    fn by(why: NoKind) -> Unfit {
        Unfit { why, began_in: None, below: None }
    }

    /// Returns the reason that a note gives, with its line.
    fn of(self, line: NoteInLine) -> NoteOutside {
        let Unfit { why, began_in, below } = self;
        NoteOutside { line, why, began_in, below }
    }
}

/// What a note outside the chord is, as far as its line has been heard.
enum Verdict {
    Explained,
    NotYetShown,
    /// It is taken as a free anticipation, with the bass under it (`NoteOutside::below`).
    AwaitsNextChord(Option<HeardNote>),
    NoKind(Unfit),
    /// A held bass pedal point, not yet ended in agreement with a chord (`pedal_end`).
    PedalPending,
}

impl Verdict {
    /// Returns the note judged, marked with what it is held as, where its kind is not yet shown.
    fn left_pending(self, note: Unresolved) -> Option<Unresolved> {
        match self {
            Verdict::Explained | Verdict::NoKind(..) => None,
            Verdict::NotYetShown => Some(Unresolved { pedal: false, ..note }),
            Verdict::PedalPending => Some(Unresolved { pedal: true, ..note }),
            Verdict::AwaitsNextChord(_) => Some(Unresolved { awaits_next_chord: true, ..note }),
        }
    }
}

/// Why a note outside the chord fits no kind of nonchord tone, as `harmo explain --trace` tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoKind {
    /// Its line approaches and leaves it in a way no kind has.
    Leaving,
    /// It stops where every voice rests, in notes that state no chord.
    StopsAtRest,
    /// It enters after a rest of every voice, in notes that state no chord.
    EntersFromRest,
    /// It was taken as a free anticipation, and its line moved on before the chord changed.
    AnticipationMovedOn,
    /// It was held as a pedal point above the bass, and its line left it before a chord agreed with it again.
    PedalLeft,
}

/// A note outside a chord, with the notes before and after it in its line, and why it fits no kind of nonchord tone. For
/// `NoKind::EntersFromRest` the line is not read, and only the note is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteOutside {
    pub line: NoteInLine,
    pub why: NoKind,
    /// For `NoKind::PedalLeft`, how its pitch class began as a chord tone. `None` where it is the bass held from the chord
    /// before, whose tone it was.
    pub began_in: Option<PedalBegan>,
    /// The bass under it, where a bass of its pitch class would be a pedal point instead.
    pub below: Option<HeardNote>,
}

impl NoteOutside {
    pub fn notes(&self) -> Vec<HeardNote> {
        let began_in = self.began_in.iter().flat_map(PedalBegan::notes);
        self.line.notes().chain(began_in).chain(self.below).collect()
    }
}

/// Judges a note outside the context's chord whose kind was not yet shown before its slice, and returns it where it
/// is still not shown.
pub fn carried(context: &ChordSliceContext, unresolved: Unresolved) -> Result<Option<Unresolved>, RuledBy> {
    let until = context.slice.start + LOOK_AHEAD;
    let note = context.slices[unresolved.onset].notes[unresolved.note];
    let line = NoteLine::heard_by_listener(context.slices, unresolved.onset, &note, until);
    let moved_on = line.next_at.is_some_and(|(slice, _)| slice <= context.index);
    let in_implied_voice =
        || resolves_in_implied_voice(context.slices, (context.chord, context.start), unresolved.onset, &line);
    let verdict = match unresolved.awaits_next_chord {
        true if in_implied_voice() => Verdict::Explained,
        true if moved_on => {
            if fires::is_on() && line.departure() == Motion::Same {
                fires::print_chord("anticipation_unanswered", context.slice.start, context.chord);
            }
            Verdict::NoKind(Unfit::by(NoKind::AnticipationMovedOn))
        }
        true => Verdict::AwaitsNextChord(None),
        false => verdict(context, (unresolved.onset, &line), unresolved.held_into_chord),
    };
    let unfit = match verdict {
        Verdict::NoKind(unfit) => unfit,
        Verdict::AwaitsNextChord(below) if moved_on => {
            Unfit { below, ..Unfit::by(NoKind::AnticipationMovedOn) }
        }
        verdict => return Ok(verdict.left_pending(unresolved)),
    };
    let ruled = unfit.of(line.heard(context.slices, (unresolved.onset, unresolved.note)));
    rules_out(match ruled.why {
        NoKind::AnticipationMovedOn => RuledBy::UnansweredAnticipation(ruled),
        _ => RuledBy::NoKind(ruled),
    })
}

/// Rules the chord out by a note outside it, so that none is held as not yet shown.
fn rules_out<T>(by: RuledBy) -> Result<Option<T>, RuledBy> {
    fails(true, || by).map(|()| None)
}

/// Reports whether a note outside a chord begun at slice `start`, struck at slice `onset` and approached and left by leap,
/// resolves by step to a member of it on the note after next of its line, as far as the look-ahead. The line is then a
/// compound melody, "leaping back and forth from one implied voice to the next" (Caplin 2024, p. 26, note 86), and in the
/// voice it implies the note is left by step, as an appoggiatura, passing tone or neighbor tone is. In Beethoven's
/// op. 18/5/iii, m. 20, the E3 of the bass D–A–E–A–F♯ passes from D to F♯. The other voice is the chord's, so the line
/// leaps from a member and to one, and the chord is one the notes have stated: its root, its third and its fifth or
/// seventh have sounded before the note. Where the three notes and those sounding with them hold a whole major or minor
/// triad that has the note, the leaps arpeggiate that triad, "a movement from one tone to another, with both tones
/// belonging to the same chord" (Kostka, Payne and Almén 2023, p. 189), and the note is a tone of it.
fn resolves_in_implied_voice(
    slices: &[Slice],
    (chord, start): (Chord, usize),
    onset: usize,
    line: &NoteLine,
) -> bool {
    let is_member = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_some();
    let (Some(previous), Some((next, _)), [leap_to, back, ..]) =
        (line.previous(), line.next_at, line.following())
    else {
        return false;
    };
    let is_heard = |member: usize| {
        let mut notes = slices[start.min(onset)..onset].iter().flat_map(|slice| &slice.notes);
        notes.any(|note| chord.member_index_enharmonic(note.tpc) == Some(member))
    };
    let sounding = slices[onset].notes.iter().chain(&slices[next].notes);
    line.comes_back_by_step()
        && [&previous, leap_to, back].into_iter().all(is_member)
        && is_heard(0)
        && is_heard(1)
        && is_heard(if chord.members().count() == 4 { 3 } else { 2 })
        && !is_in_whole_triad(sounding.chain([&previous]), line.note().midi.rem_euclid(12))
}

/// The lines of the notes pending at one slice, each heard by the listener up to the look-ahead (`NoteLine::heard_by_listener`)
/// and followed once when first needed, since the histories tested at a slice share their pending notes. It must
/// be read at one slice only.
#[derive(Default)]
pub struct PendingLines {
    found: Mutex<FastHashMap<(usize, usize), Arc<NoteLine>>>,
}

impl PendingLines {
    /// Returns the line of a pending note, heard from slice `index`.
    fn line(&self, slices: &[Slice], index: usize, pending: &Unresolved) -> Arc<NoteLine> {
        let lock = || self.found.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let at = (pending.onset, pending.note);
        if let Some(line) = lock().get(&at) {
            return Arc::clone(line);
        }
        let note = slices[pending.onset].notes[pending.note];
        let until = slices[index].start + LOOK_AHEAD;
        let line = Arc::new(NoteLine::heard_by_listener(slices, pending.onset, &note, until));
        lock().insert(at, Arc::clone(&line));
        line
    }
}

/// Returns the pedal point that a history whose chord held `before` held as not yet ended (`pedal_end`), where it
/// keeps a chord, `chord`, from beginning at slice `index`: one whose line leaves it at this slice ends without any chord
/// agreeing with it, when a pedal "finally ends up as a chord tone when the harmony is once more in agreement with
/// it" (Kostka, Payne and Almén 2023, p. 210), so it fits no kind under the chord before, which that history cannot
/// have held. The chord beginning there agrees with it where it has the pedal's pitch class. A note whose line shows
/// another kind, by which it would stand under the chord before, is no pedal that must end so: the next chord does
/// not judge how the kinds of the chord before resolve.
pub fn pedal_left(
    (slices, index, lines): (&[Slice], usize, &PendingLines),
    before: &ChordListening,
    chord: Chord,
) -> Option<NoteInLine> {
    let left = before.unresolved().filter(|unresolved| unresolved.pedal).find_map(|pending| {
        let note = slices[pending.onset].notes[pending.note];
        let line = lines.line(slices, index, &pending);
        let (slice, next) = line.next_at?;
        let class = note.midi.rem_euclid(12);
        let agrees = chord.members().any(|tpc| i32::from(pitch_class(tpc)) == class);
        let other_kind = line.kind(pending.held_into_chord, false).is_some()
            || matches!(
                (line.approach(), line.departure()),
                (Motion::Silence, Motion::Step(_)) | (_, Motion::Silence)
            );
        let leaves = slice <= index && slices[slice].notes[next].midi.rem_euclid(12) != class;
        (leaves && !other_kind && !agrees).then(|| line.heard(slices, (pending.onset, pending.note)))
    });
    if left.is_some() && fires::is_on() {
        fires::print("upper_pedal_change", slices[index].start, slices[index].start, None);
    }
    left
}

/// Returns the notes outside the context's chord that its slice brings, by their places among the slice's notes:
/// every note sounding where the segment opens, and the notes struck later.
pub fn struck_outside(context: &ChordSliceContext) -> impl Iterator<Item = usize> {
    let notes = context.slice.notes.iter().enumerate();
    let judged = notes.filter(|(_, note)| context.is_opening || note.attacked);
    judged
        .filter(|(_, note)| context.chord.member_index_enharmonic(note.tpc).is_none())
        .map(|(index, _)| index)
}

/// Judges a note outside the context's chord that its slice brings, and returns it where its kind is not yet shown.
pub fn struck(context: &ChordSliceContext, index: usize) -> Result<Option<Unresolved>, RuledBy> {
    let note = &context.slice.notes[index];
    let mut unresolved = Unresolved {
        onset: context.index,
        note: index,
        held_into_chord: false,
        awaits_next_chord: false,
        pedal: false,
    };
    if !context.is_opening && enters_from_general_rest(context.slices, context.index) {
        fired_at_rest(context);
        let note = HeardNote::at(context.slices, (context.index, index));
        let line = NoteInLine { note, before: None, next: None };
        return rules_out(RuledBy::NoKind(Unfit::by(NoKind::EntersFromRest).of(line)));
    }
    let line = heard(context, note);
    unresolved.held_into_chord = context.is_opening && line.held;
    match verdict(context, (context.index, &line), unresolved.held_into_chord) {
        Verdict::NoKind(unfit) => {
            rules_out(RuledBy::NoKind(unfit.of(line.heard(context.slices, (context.index, index)))))
        }
        verdict => Ok(verdict.left_pending(unresolved)),
    }
}

/// Returns the line of a note struck at the context's slice, as far as the look-ahead (`NoteLine::heard_by_listener`).
fn heard(context: &ChordSliceContext, note: &SliceNote) -> NoteLine {
    NoteLine::heard_by_listener(context.slices, context.index, note, context.slice.start + LOOK_AHEAD)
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
    if fires::is_on() && matches!(verdict, Verdict::NoKind(..)) {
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
        && is_ninth(context.chord, line.note().tpc)
        && let Some(verdict) = ninth_left(context, line)
    {
        return (verdict, Why::Ninth);
    }
    let began_in = upper_pedal(context.slices, onset, &line.note());
    let began_as_chord_tone = began_in.is_some() || is_pedal_bass;
    let mut pedal_left = false;
    if began_as_chord_tone && is_bass {
        if fires::is_on() && crosses_long_rest(context.slices, onset, &line.note()) {
            fires::print("pedal_rest", context.slice.start, context.slice.start, None);
        }
        let why = if is_pedal_bass { Why::PedalBass } else { Why::UpperPedal };
        // A bass pedal left before it ends in agreement is no pedal; the note is judged as any other below.
        match pedal_end(context, line) {
            Verdict::NoKind(..) => pedal_left = true,
            verdict => return (verdict, why),
        }
    }
    if let Some(kind) = line.kind(held_into_chord, began_as_chord_tone && !pedal_left) {
        if kind == NonchordKind::PedalPoint
            && fires::is_on()
            && crosses_long_rest(context.slices, onset, &line.note())
        {
            fires::print("pedal_rest", context.slice.start, context.slice.start, None);
        }
        let upper = kind == NonchordKind::PedalPoint && !is_pedal_bass;
        let is_pending = is_pending(context, line, kind);
        let why = if upper { Why::UpperPedal } else { Why::Kind { kind, is_pending } };
        return (of_kind(is_pending), why);
    }
    if sounds_to_end(context.slices, onset, &line.note()) {
        return (Verdict::NotYetShown, Why::NotShown);
    }
    let below = || match began_as_chord_tone && !is_bass {
        true => HeardNote::lowest(context.slices, onset),
        false => None,
    };
    let no_kind = |why| {
        let began_in = began_in.filter(|_| why == NoKind::PedalLeft);
        Verdict::NoKind(Unfit { why, began_in, below: below() })
    };
    match (line.approach(), line.departure()) {
        (Motion::Leap(_), Motion::Leap(_))
            if resolves_in_implied_voice(context.slices, (context.chord, context.start), onset, line) =>
        {
            (Verdict::Explained, Why::ImpliedVoice)
        }
        (Motion::Leap(_), Motion::Leap(_)) => (Verdict::AwaitsNextChord(below()), Why::FreeAnticipation),
        (Motion::Silence, Motion::Step(_)) => {
            let is_pending = is_pending(context, line, NonchordKind::Appoggiatura);
            (of_kind(is_pending), Why::AfterRest { is_pending })
        }
        (_, Motion::Silence) if stops_at_general_rest(context.slices, onset, &line.note()) => {
            fired_at_rest(context);
            (no_kind(NoKind::StopsAtRest), Why::NoKind)
        }
        (_, Motion::Silence) => (Verdict::Explained, Why::LineStops),
        (_, Motion::Beyond) => (Verdict::NotYetShown, Why::NotShown),
        _ if pedal_left => {
            if fires::is_on() {
                fires::print("upper_pedal", context.slice.start, context.slice.start, None);
            }
            (no_kind(NoKind::PedalLeft), Why::NoKind)
        }
        _ => (no_kind(NoKind::Leaving), Why::NoKind),
    }
}

/// Judges a held bass pedal point by its end: a pedal "finally ends up as a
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
        Some(_) => Verdict::NoKind(Unfit::by(NoKind::PedalLeft)),
    }
}

/// Judges a seventh chord's ninth above the bass by how its line leaves it (decision 10): "the 9th of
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

/// Reports whether a note outside the context's chord whose line makes a nonchord tone of `kind` moves on only after the
/// context's slice, so that it is judged again there. The kinds whose resolution is no next note of the chord are not: the
/// pedal point, the neighbor group, the anticipation and the embellished suspension.
fn is_pending(context: &ChordSliceContext, line: &NoteLine, kind: NonchordKind) -> bool {
    use NonchordKind::{Anticipation, EmbellishedSuspension, NeighborGroup, PedalPoint};
    !matches!(kind, PedalPoint | NeighborGroup | Anticipation | EmbellishedSuspension)
        && line.next_at.is_some_and(|(slice, _)| slice > context.index)
}

/// Returns the verdict on a note whose line makes a nonchord tone of a kind, given whether it is pending (`is_pending`).
fn of_kind(is_pending: bool) -> Verdict {
    if is_pending { Verdict::NotYetShown } else { Verdict::Explained }
}

/// Reports whether a note struck at slice `onset` goes on a pitch class that its line has sounded since an earlier
/// slice, where it was a member of a major or minor triad whose three notes sounded: a pedal point that "begins as
/// a chord tone" (Kostka, Payne and Almén 2023, p. 210), above the bass. Returns how it began.
pub(super) fn upper_pedal(slices: &[Slice], onset: usize, note: &SliceNote) -> Option<PedalBegan> {
    let (start, begun) = pedal_begun(slices, onset, note);
    let pitch_class = note.midi.rem_euclid(12);
    (start..onset).find_map(|index| {
        let triad = whole_triad_with(&slices[index].notes, pitch_class)?;
        let of_class = |class| HeardNote::find(slices, index, |note| note.midi.rem_euclid(12) == class);
        let is_begun = |note: &SliceNote| is_same_line(note, &begun) && note.midi == begun.midi;
        let triad = HeardNotes::found(triad.into_iter().filter_map(of_class));
        Some(PedalBegan { since: HeardNote::find(slices, start, is_begun)?, triad })
    })
}

/// Reports whether a pitch class is a member of a major or minor triad whose three notes are among those given.
fn is_in_whole_triad<'a>(notes: impl IntoIterator<Item = &'a SliceNote>, pitch_class: i32) -> bool {
    whole_triad_with(notes, pitch_class).is_some()
}

/// Returns the pitch classes of a major or minor triad that has a pitch class as a member and whose three notes are among
/// those given, if there is one.
fn whole_triad_with<'a>(
    notes: impl IntoIterator<Item = &'a SliceNote>,
    pitch_class: i32,
) -> Option<[i32; 3]> {
    let classes = notes.into_iter().fold(0u16, |set, n| set | 1 << n.midi.rem_euclid(12));
    let sounds = |pc: i32| classes & 1 << pc.rem_euclid(12) != 0;
    let on = |root: i32| [[0, 4, 7], [0, 3, 7]].map(|triad| triad.map(|interval| (root + interval) % 12));
    let holds = |triad: &[i32; 3]| triad.iter().all(|&pc| sounds(pc)) && triad.contains(&pitch_class);
    (0..12).flat_map(on).find(holds)
}

/// Prints where a note that rules the chord out is a ninth its line does not leave as a member, the held bass left
/// before it ends in agreement, with `HARMO_LISTENER_FIRES` set.
fn fired_at_pedal_or_ninth(context: &ChordSliceContext, onset: usize, note: &SliceNote) {
    let is_bass = context.slices[onset].bass().is_some_and(|bass| bass.midi == note.midi);
    let pitch_class = note.midi.rem_euclid(12);
    let is_pedal_bass = context
        .held_bass
        .is_some_and(|held| held.began_as_chord_tone && held.midi.rem_euclid(12) == pitch_class);
    let name = if !is_bass && is_ninth(context.chord, note.tpc) {
        "ninth_left"
    } else if is_bass && is_pedal_bass {
        "bass_pedal_left"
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
    after_rest && states_no_chord(slices, index)
}

/// Reports whether the note struck at slice `onset` stops where every voice rests, in notes that state no chord.
fn stops_at_general_rest(slices: &[Slice], onset: usize, note: &SliceNote) -> bool {
    let same = |n: &SliceNote| crate::score::lines::is_same_line(n, note) && n.midi == note.midi;
    let goes_on = |slice: &Slice| slice.notes.iter().any(|n| same(n) && !n.attacked);
    let release = (onset + 1..slices.len()).find(|&i| !goes_on(&slices[i]));
    release.is_some_and(|i| slices[i].notes.is_empty()) && states_no_chord(slices, onset)
}
