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
use crate::score::lines::{Adjacent, previous_across_rest, previous_in_line};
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
        let other = another_chord(slice, chord, false);
        let is_held = bass.midi == change.bass || !bass.attacked;
        let returns = other.is_none() && returns(slice, chord, change.other);
        return match (returns, is_held) {
            (true, _) => Ok(None),
            (false, true) => Ok(Some(ChangeInPlay { other: change.other | other.unwrap_or(0), ..change })),
            (false, false) => Err(Ruled::ChangeNotReturned),
        };
    }
    let Some(other) = another_chord(slice, chord, true) else { return Ok(None) };
    if bass.attacked {
        approach(context, bass)?;
    }
    Ok(Some(ChangeInPlay { bass: bass.midi, from_start: false, other }))
}

/// How the bass before is read where the bass's line rests just before the bass (decision 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterRest {
    /// The lowest note of the slice before, whatever line sounds it.
    SliceBefore,
    /// The line's last note before the rest where the bass is struck again at its pitch, as a pedal point "may
    /// also contain rests" (KPA p. 211); otherwise no note, since a note entering after silence is approached by
    /// none, and a passing or neighbor tone is approached by step or from the same tone (B&S p. 129).
    SamePitch,
    /// The line's last note before the rest, however long the rest.
    LineBefore,
    /// No note: a note entering after silence is approached by none.
    NoNote,
}

impl AfterRest {
    /// The reading that the trial settings choose.
    pub fn chosen() -> AfterRest {
        match (is_on(Alternative::BassAcrossRest), is_on(Alternative::BassAfterRest)) {
            (true, true) => AfterRest::NoNote,
            (true, false) => AfterRest::LineBefore,
            (false, true) => AfterRest::SamePitch,
            (false, false) => AfterRest::SliceBefore,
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
        (_, AfterRest::SamePitch) => {
            line_before(slices, index, bass).filter(|before| before.midi == bass.midi)
        }
        (_, AfterRest::LineBefore) => line_before(slices, index, bass),
        (_, AfterRest::NoNote) => None,
    }
}

/// Returns why the bass struck where the notes state another chord is no passing or neighbor tone and no pedal
/// point, if it came to its pitch by neither step nor the same tone.
fn approach(context: &ChordSliceContext, bass: &SliceNote) -> Result<(), Ruled> {
    let (slices, index) = (context.slices, context.index);
    let after_rest = AfterRest::chosen();
    let is_step_or_held = |after_rest| {
        bass_before(slices, index, bass, after_rest)
            .is_some_and(|before| matches!(motion(&before, bass), Motion::Same | Motion::Step(_)))
    };
    let is_kept = is_step_or_held(after_rest);
    if fires::is_on()
        && after_rest != AfterRest::SliceBefore
        && is_kept != is_step_or_held(AfterRest::SliceBefore)
    {
        let kind = if is_kept { "bass_after_rest_keeps" } else { "bass_after_rest_rules" };
        fires::print_chord(kind, context.slice.start, context.chord);
    }
    let rests = !matches!(previous_in_line(slices, index, bass), Adjacent::Note { .. });
    match (is_kept, rests && matches!(after_rest, AfterRest::SamePitch | AfterRest::NoNote)) {
        (true, _) => Ok(()),
        (false, true) => Err(Ruled::ChangeAfterRest),
        (false, false) => Err(Ruled::ChangeByLeap),
    }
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
    Some(ChangeInPlay { bass: bass.midi, from_start: true, other })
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

/// Returns the pitch classes of the members of every triad that the notes sounding in the slice state against
/// `chord`, as `states_another_chord` reads them, or `None` where they state none.
fn another_chord(slice: &Slice, chord: Chord, needs_struck: bool) -> Option<u16> {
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
    for root in &slice.notes {
        for &quality in &TRIADS {
            let members = quality.template().iter().map(|interval| root.tpc + interval);
            let is_held_through = is_on(Alternative::ChangeShared) && shares_two(&mut members.clone());
            let is_stated = members.clone().all(sounds)
                && members.clone().any(|tpc| is_outside_triad(root.tpc, quality, tpc))
                && !is_held_through;
            if is_stated {
                classes |= members.fold(0, |set, tpc| set | 1 << pitch_class(tpc));
            }
        }
    }
    (classes != 0).then_some(classes)
}

/// Returns whether a pitch lies a minor or major seventh above the chord's root.
fn is_seventh_of(chord: Chord, tpc: Tpc) -> bool {
    [chord.root - 2, chord.root + 5].map(pitch_class).contains(&pitch_class(tpc))
}
