//! Where the chord changes (decision 9 of docs/design/listener-state.md): once the notes state another chord,
//! the reading that hears the chord before going on is ruled out, unless the other chord is a passing or
//! neighbor chord, "that involve[s] a passing or neighbor tone in the bass" (Burstein and Straus 2016, p. 330),
//! or lies over a pedal point (Kostka, Payne and Almén 2023, p. 210). A bass that comes to the other chord by
//! leap is neither, and where its line rests just before it, the trial setting `listener_bass_after_rest` chooses
//! how the bass before is read (`AfterRest`).
//! Where it came by step, or is held, a change is in play until the return of the chord before settles the other
//! as embellishing it (KPA pp. 137, 140); a bass that moves on before the chord
//! returns shows the other chord lies not between two statements of the chord before. The other chord goes on
//! until the chord before returns, not only while all its notes sound: its notes may go on one at a time, as
//! "some (or all) of the chord tones may appear in succession" (B&S p. 125). The chord returns where no note of
//! the other chord outside it still sounds and a member of its own that the other lacks sounds.
//!
//! With `listener_pedal_root` on, a held bass that is the root of a chord the notes state over it is no pedal of
//! the chord held, since a pedal "contains the root of the prolonged harmony" (Caplin 1998, p. 25) and "begins as
//! a chord tone, then becomes an NCT as the harmonies around it change" (KPA p. 210): such a bass is the stated
//! chord's own, and the chord held leaves play as over a bass that moved. At 2 this holds as well for a change in
//! play from the chord's first slice that goes on over the bass it began over.
//!
//! The notes may also state another chord at a chord's first slice. The chord has then not been stated, so the
//! other chord lies between no two statements of it; it may still be the chord heard, its arrival delayed by
//! accented embellishing tones: "the complete harmony might appear only when the embellishment resolves to the
//! chord tone" (B&S p. 285), as the cadential six-four's sixth and fourth resolve over the dominant's root
//! (KPA p. 135), and at a cadence the new chord "begins as soon as the tonic note is reached in the bass", the
//! notes above being suspensions or retardations (KPA pp. 198, 211). In each the embellishments resolve over the
//! chord's own bass. So a change is in play from the first slice until the chord's own members sound without
//! the other chord's, which settles the chord, and the bass moving first rules the chord out: it never arrived
//! over its bass.
//! Whether the other chord is still stated is read from the notes sounding, struck or held, since a chord held
//! on has not given way to the one it embellished.

use super::Ruled;
use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChangeInPlay;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::fires;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::score::lines::{Adjacent, is_same_line, previous_across_rest, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// The triads, by quality.
const TRIADS: [Quality; 4] = [Quality::Major, Quality::Minor, Quality::Diminished, Quality::Augmented];

/// Returns the change in play after the context's slice, given the one in play before it, or why the notes
/// rule the chord out.
pub fn follow(
    context: &ChordSliceContext,
    before: Option<ChangeInPlay>,
) -> Result<Option<ChangeInPlay>, Ruled> {
    let (slice, chord) = (context.slice, context.chord);
    let Some(bass) = slice.bass() else { return Ok(before) };
    if let Some(change) = before {
        let stated = stated_triads(slice, chord, false);
        let other = stated.map(|stated| stated.members);
        let is_held = bass.midi == change.bass || !bass.attacked;
        let over_pedal = change.over_pedal || (change.from_start && is_on(Alternative::PedalRootFromStart));
        if over_pedal && is_held && stated.is_some_and(|stated| stated.has_root(bass)) {
            fired_over_root(context);
            return Err(Ruled::ChangeOverRoot);
        }
        let returns = other.is_none() && returns(slice, chord, change.other);
        if !returns && outlasts(context, change) {
            if fires::is_on() {
                fires::print_chord("change_outlasts_rules", slice.start, chord);
            }
            return Err(Ruled::ChangeOutlasts);
        }
        return match (returns, is_held) {
            (true, _) => Ok(None),
            (false, true) => Ok(Some(ChangeInPlay { other: change.other | other.unwrap_or(0), ..change })),
            (false, false) => Err(Ruled::ChangeNotReturned),
        };
    }
    let Some(stated) = stated_triads(slice, chord, true) else { return Ok(None) };
    let mut passing_since = 0;
    let step = if bass.attacked { approach(context, bass)? } else { 0 };
    let moved = step != 0;
    if moved && is_on(Alternative::ChangeOutlasts) {
        passing_since = context.index as u32;
    }
    let over_pedal = !moved && is_on(Alternative::PedalRoot);
    if over_pedal && stated.has_root(bass) {
        fired_over_root(context);
        return Err(Ruled::ChangeOverRoot);
    }
    Ok(Some(ChangeInPlay {
        bass: bass.midi,
        from_start: false,
        other: stated.members,
        passing_since,
        over_pedal,
        step: if is_on(Alternative::ChangeUnsettled) { step } else { 0 },
    }))
}

/// Reports whether a history whose chord, `before`, holds a change still in play may not open `chord` at the
/// slice (decision 9, `listener_change_unsettled`). The chord before is kept through the other chord only until
/// it returns: the other chord is a passing or neighbor chord, "that involve[s] a passing or neighbor tone in the
/// bass" (Burstein and Straus 2016, p. 330), a neighbor tone that "leaves a chord tone by step and returns to it"
/// (B&S p. 556), or lies over a pedal point that "finally ends up as a chord tone when the harmony is once
/// more in agreement with it" (Kostka, Payne and Almén 2023, p. 210); a change at the chord's first slice delays
/// its arrival until "the embellishment resolves to the chord tone" (B&S p. 285). A history that goes on to
/// another chord with the change still in play heard none of these. It may open the chord where the chord before
/// returns in it, the chord opening having its root, spelled alike, or where the bass goes on by step in the direction it came
/// to the other chord by: a passing chord lies "between two more structurally important chords" and "serves to
/// connect or prolong them" (KPA p. 661), its bass passing on. With `listener_change_unsettled` at 2, a change
/// over a held bass need not settle, since a pedal only "customarily begins and ends as a member of that
/// harmony" (Piston 1987, p. 132); at 3, only a change over a bass come by step must settle; at 4, a change at the
/// chord's first slice need not; at 5, as at 4, and a bass that leaves the other chord's bass by step in either
/// direction, as a passing or neighbor tone is left (B&S pp. 128–129), lets the history go on. It reads the slice and the one before it. Where `report` is set, it prints where
/// it rules a history out, with `HARMO_LISTENER_FIRES` set.
pub fn unsettled_at_opening(
    slices: &[Slice],
    index: usize,
    before: Chord,
    change: ChangeInPlay,
    chord: Chord,
    report: bool,
) -> bool {
    if chord.root == before.root {
        return false;
    }
    let is_held = change.step == 0 && !change.from_start;
    if is_held && is_on(Alternative::ChangeUnsettledHeld) {
        return false;
    }
    if change.from_start && is_on(Alternative::ChangeUnsettledStart) {
        return false;
    }
    let bass = slices[index].bass();
    let bass_before = index.checked_sub(1).and_then(|i| slices[i].bass());
    let passes_on = match (bass_before, bass) {
        (Some(from), Some(to)) => {
            let step = motion(from, to);
            let leaves_by_step =
                is_on(Alternative::ChangeUnsettledStepAny) && matches!(step, Motion::Step(_));
            to.attacked
                && from.midi == change.bass
                && ((change.step != 0 && step == Motion::Step(change.step)) || leaves_by_step)
        }
        _ => false,
    };
    if !passes_on && report && fires::is_on() {
        let kind = match (change.from_start, is_held) {
            (true, _) => "change_unsettled_rules_start",
            (false, true) => "change_unsettled_rules_held",
            (false, false) => "change_unsettled_rules_step",
        };
        fires::print_chord(kind, slices[index].start, before);
    }
    !passes_on
}

/// Prints where a held bass that is the root of the chord stated over it rules out the chord held, with
/// `HARMO_LISTENER_FIRES` set.
fn fired_over_root(context: &ChordSliceContext) {
    if fires::is_on() {
        fires::print_chord("pedal_root_rules", context.slice.start, context.chord);
    }
}

/// Reports whether a passing or neighbor chord in play has lasted longer than the chord it would embellish was
/// heard before it: a passing chord is "inserted between two more structurally important chords" (KPA p. 661),
/// and such chords "often appear in metrically weak positions" (B&S p. 320), so one that outlasts the chord
/// before is no embellishment of it (`listener_change_outlasts`).
fn outlasts(context: &ChordSliceContext, change: ChangeInPlay) -> bool {
    if change.passing_since == 0 || change.from_start {
        return false;
    }
    let slices = context.slices;
    let since = slices[change.passing_since as usize].start;
    let heard_before = since - slices[context.start.min(change.passing_since as usize)].start;
    let lasted = context.slice.start + context.slice.duration - since;
    let times = if is_on(Alternative::ChangeOutlastsTwice) { 2.0 } else { 1.0 };
    lasted > times * heard_before + 1e-6
}

/// How the bass before is read where the bass's line rests just before the bass (decision 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterRest {
    /// The lowest note of the slice before, whatever line sounds it.
    SliceBefore,
    /// No note: a note entering after silence is approached by none, and a passing or neighbor tone is
    /// approached by step or from the same tone (B&S pp. 128–129).
    NoNote,
    /// The line's last note before the rest where the bass is struck again at its pitch, as a pedal point "may
    /// also contain rests" (KPA p. 211); otherwise no note.
    SamePitch,
    /// The bass as heard: the lowest note of the slice before, where it stops as the bass is struck and sounds in
    /// another line of the bass's own part (with `Heard::AnyPart`, of any part); otherwise no note.
    Heard(Joined),
}

/// Which lines may sound the bass as heard just before a bass whose own line rests (`AfterRest::Heard`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joined {
    /// Another line of the bass's part, as another voice of a keyboard part.
    SamePart,
    /// Any line.
    AnyPart,
}

impl AfterRest {
    /// The reading that the trial settings choose.
    pub fn chosen() -> AfterRest {
        let joined = match (is_on(Alternative::BassHeardAnyPart), is_on(Alternative::BassHeardSamePart)) {
            (true, _) => Some(Joined::AnyPart),
            (false, true) => Some(Joined::SamePart),
            (false, false) => None,
        };
        match (is_on(Alternative::BassPedalRest), is_on(Alternative::BassAfterRest), joined) {
            (true, _, _) => AfterRest::SamePitch,
            (false, true, Some(joined)) => AfterRest::Heard(joined),
            (false, true, None) => AfterRest::NoNote,
            (false, false, _) => AfterRest::SliceBefore,
        }
    }
}

/// Returns the note the bass came from: the note before it in its own line, or where its line rests just before
/// it, the note that `after_rest` reads.
pub fn bass_before(
    slices: &[Slice],
    index: usize,
    bass: &SliceNote,
    after_rest: AfterRest,
) -> Option<SliceNote> {
    match (previous_in_line(slices, index, bass), after_rest) {
        (Adjacent::Note { slice, index }, _) => Some(slices[slice].notes[index]),
        (_, AfterRest::SliceBefore) => index.checked_sub(1).and_then(|i| slices[i].bass()).copied(),
        (_, AfterRest::NoNote) => None,
        (_, AfterRest::SamePitch) => {
            line_before(slices, index, bass).filter(|before| before.midi == bass.midi)
        }
        (_, AfterRest::Heard(joined)) => heard_before(slices, index, bass, joined),
    }
}

/// Returns the bass as heard just before the bass struck at slice `index`, whose own line rests there: the lowest
/// note of the slice before, where it stops as the bass is struck and its line may be heard as the bass's.
fn heard_before(slices: &[Slice], index: usize, bass: &SliceNote, joined: Joined) -> Option<SliceNote> {
    let before = *slices.get(index.checked_sub(1)?)?.bass()?;
    let goes_on =
        slices[index].notes.iter().any(|n| is_same_line(n, &before) && n.midi == before.midi && !n.attacked);
    let is_joined = joined == Joined::AnyPart || before.part == bass.part;
    (is_joined && !goes_on).then_some(before)
}

/// Returns why the bass struck where the notes state another chord is no passing or neighbor tone and no pedal
/// point, if it came to its pitch by neither step nor the same tone; otherwise the direction of its step, up (1)
/// or down (-1), or 0 where it came from the same tone.
fn approach(context: &ChordSliceContext, bass: &SliceNote) -> Result<i8, Ruled> {
    let (slices, index) = (context.slices, context.index);
    let after_rest = match AfterRest::chosen() {
        AfterRest::SamePitch if is_on(Alternative::PedalRestSounded) && !sounded_under(context, bass) => {
            if fires::is_on() && bass_before(slices, index, bass, AfterRest::SamePitch).is_some() {
                fires::print_chord("pedal_rest_sounded_rules", context.slice.start, context.chord);
            }
            AfterRest::NoNote
        }
        chosen => chosen,
    };
    let is_step_or_held = |after_rest| {
        bass_before(slices, index, bass, after_rest)
            .is_some_and(|before| matches!(motion(&before, bass), Motion::Same | Motion::Step(_)))
    };
    let is_kept = is_step_or_held(after_rest);
    if fires::is_on() {
        if let AfterRest::Heard(_) = after_rest {
            if is_kept != is_step_or_held(AfterRest::NoNote) {
                fires::print_chord("bass_heard_keeps", context.slice.start, context.chord);
            }
        } else if after_rest != AfterRest::SliceBefore && is_kept != is_step_or_held(AfterRest::SliceBefore) {
            let kind = if is_kept { "bass_after_rest_keeps" } else { "bass_after_rest_rules" };
            fires::print_chord(kind, context.slice.start, context.chord);
        }
    }
    let rests = !matches!(previous_in_line(slices, index, bass), Adjacent::Note { .. });
    let step = match bass_before(slices, index, bass, after_rest).map(|before| motion(&before, bass)) {
        Some(Motion::Step(direction)) => direction,
        _ => 0,
    };
    let by_step = step != 0;
    if is_kept {
        super::record::note(|| super::record::Event::Approach {
            at: index,
            by_step,
            rests,
            before: bass_before(slices, index, bass, after_rest).map(|before| before.midi),
        });
    }
    match (is_kept, rests && after_rest != AfterRest::SliceBefore) {
        (true, _) => Ok(step),
        (false, true) => Err(Ruled::ChangeAfterRest),
        (false, false) => Err(Ruled::ChangeByLeap),
    }
}

/// Reports whether the bass's line sounded under the context's chord before it rested just before the bass: a
/// pedal point "starts out as a chord tone and only later becomes dissonant against the chords above it" (KPA
/// p. 198), so a bass struck again after a rest prolongs only a chord it sounded under (`listener_pedal_rest_sounded`).
/// With `listener_pedal_rest_sounded` at 2, only a chord whose root it is: the bass of a pedal is "almost always
/// the root of the basic chord" (Aldwell, Schachter and Cadwallader 2019, p. 407), and a pedal "contains the root
/// of the prolonged harmony" (Caplin 1998, p. 25). A line that does not rest just before the bass sounded under it.
fn sounded_under(context: &ChordSliceContext, bass: &SliceNote) -> bool {
    if let Adjacent::Note { .. } = previous_in_line(context.slices, context.index, bass) {
        return true;
    }
    let is_root = pitch_class(context.chord.root) == pitch_class(bass.tpc);
    let sounded = match previous_across_rest(context.slices, context.index, bass, f64::INFINITY) {
        Adjacent::Note { slice, .. } => slice >= context.start,
        Adjacent::Silence | Adjacent::Beyond => false,
    };
    sounded && (is_root || !is_on(Alternative::PedalRestRoot))
}

/// Returns the last note of the bass's line before a rest just before it, nearest in pitch among those sounding
/// last.
fn line_before(slices: &[Slice], index: usize, bass: &SliceNote) -> Option<SliceNote> {
    match previous_across_rest(slices, index, bass, f64::INFINITY) {
        Adjacent::Note { slice, index } => Some(slices[slice].notes[index]),
        Adjacent::Silence | Adjacent::Beyond => None,
    }
}

/// Returns the change in play at a chord's first slice: where the notes sounding there state another chord.
pub fn enter(context: &ChordSliceContext) -> Option<ChangeInPlay> {
    let bass = context.slice.bass()?;
    let other = another_chord(context.slice, context.chord, false)?;
    Some(ChangeInPlay {
        bass: bass.midi,
        from_start: true,
        other,
        passing_since: 0,
        over_pedal: false,
        step: 0,
    })
}

/// Returns whether the notes of the slice bring `chord` back after the other chord, whose members' pitch
/// classes are `other`: no note of the other chord outside `chord` still sounds, and a member of `chord` that
/// the other chord lacks sounds. A note the two share does not tell them apart, so it brings neither back.
fn returns(slice: &Slice, chord: Chord, other: u16) -> bool {
    let class = |note: &SliceNote| 1u16 << pitch_class(note.tpc);
    let is_member = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_some();
    let is_outside = |note: &SliceNote| !is_member(note) && !is_seventh_of(chord, note.tpc);
    let lingers = slice.notes.iter().any(|note| is_outside(note) && other & class(note) != 0);
    let comes_back = slice.notes.iter().any(|note| is_member(note) && other & class(note) == 0);
    !lingers && comes_back
}

/// Returns whether the notes sounding in the slice state a chord other than `chord`: a note outside it is
/// struck, and the notes sounding hold a whole triad, as spelled, with a note outside it. A seventh above the
/// chord's root counts as no note outside it, since a seventh heard for part of the chord, member or passing,
/// changes no chord (Kostka, Payne and Almén 2023, p. 219), and the leading-tone triad it makes with the upper
/// notes of a dominant is no change of chord either (p. 102; decision 11).
pub fn states_another_chord(slice: &Slice, chord: Chord) -> bool {
    another_chord(slice, chord, true).is_some()
}

/// Returns whether the notes sounding in the slice, struck or held, hold a whole triad, as spelled, with a note
/// outside `chord`, as `states_another_chord` reads them.
pub fn sounds_another_chord(slice: &Slice, chord: Chord) -> bool {
    another_chord(slice, chord, false).is_some()
}

/// The triads the notes sounding in a slice state against a chord.
#[derive(Clone, Copy, Debug)]
struct Stated {
    /// The pitch classes of their members, as a set of bits.
    members: u16,
    /// The pitch classes of their roots, as a set of bits.
    roots: u16,
}

impl Stated {
    /// Reports whether the note is the root of a triad stated.
    fn has_root(self, note: &SliceNote) -> bool {
        self.roots & 1 << pitch_class(note.tpc) != 0
    }
}

/// Returns the pitch classes of the members of every triad that the notes sounding in the slice state against
/// `chord`, as `states_another_chord` reads them, or `None` where they state none.
fn another_chord(slice: &Slice, chord: Chord, needs_struck: bool) -> Option<u16> {
    stated_triads(slice, chord, needs_struck).map(|stated| stated.members)
}

/// Returns the triads that the notes sounding in the slice state against `chord`, as `another_chord` reads them.
fn stated_triads(slice: &Slice, chord: Chord, needs_struck: bool) -> Option<Stated> {
    let is_seventh = |tpc: Tpc| is_seventh_of(chord, tpc);
    let is_outside = |tpc: Tpc| chord.member_index_enharmonic(tpc).is_none() && !is_seventh(tpc);
    let is_dominant = matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let leading_tone_triad = is_on(Alternative::DominantChange) && is_dominant;
    let is_outside_triad = |root: Tpc, quality: Quality, tpc: Tpc| {
        let is_leading = leading_tone_triad && quality == Quality::Diminished && root == chord.root + 4;
        is_outside(tpc) || (is_leading && chord.member_index_enharmonic(tpc).is_none())
    };
    let struck_outside = |tpc: Tpc| is_outside(tpc) || (leading_tone_triad && is_seventh(tpc));
    if !slice.notes.iter().any(|note| (note.attacked || !needs_struck) && struck_outside(note.tpc)) {
        return None;
    }
    let sounds = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let shares_two = |members: &mut dyn Iterator<Item = Tpc>| {
        members.filter(|&tpc| chord.member_index_enharmonic(tpc).is_some()).count() >= 2
    };
    let mut classes = 0u16;
    let mut roots = 0u16;
    for root in &slice.notes {
        for &quality in &TRIADS {
            let members = quality.template().iter().map(|interval| root.tpc + interval);
            let is_held_through = is_on(Alternative::ChangeShared) && shares_two(&mut members.clone());
            let is_stated = members.clone().all(sounds)
                && members.clone().any(|tpc| is_outside_triad(root.tpc, quality, tpc))
                && !is_held_through;
            if is_stated {
                classes |= members.fold(0, |set, tpc| set | 1 << pitch_class(tpc));
                roots |= 1 << pitch_class(root.tpc);
            }
        }
    }
    (classes != 0).then_some(Stated { members: classes, roots })
}

/// Returns whether a pitch lies a minor or major seventh above the chord's root.
fn is_seventh_of(chord: Chord, tpc: Tpc) -> bool {
    [chord.root - 2, chord.root + 5].map(pitch_class).contains(&pitch_class(tpc))
}
