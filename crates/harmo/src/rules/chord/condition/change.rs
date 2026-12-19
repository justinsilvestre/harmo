//! Where the chord changes (decision 9 of docs/design/listener-state.md): once the notes state another chord,
//! the reading that hears the chord before going on is ruled out, unless the other chord is a passing or
//! neighbor chord, "that involve[s] a passing or neighbor tone in the bass" (Burstein and Straus 2016, p. 330),
//! or lies over a pedal point (Kostka, Payne and Almén 2023, p. 210). A bass that comes to the other chord by
//! leap is neither, and where its line rests just before it, no note approaches it unless it is struck again at the
//! pitch its line rested on (`AfterRest`).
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
use crate::score::lines::{Adjacent, is_same_line, onset_index, previous_across_rest, previous_in_line};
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
        let stated = stated_triads(slice, chord, Struck::Any);
        let other = stated.map(|stated| stated.members);
        let is_held = bass.midi == change.bass || !bass.attacked;
        let returns = other.is_none() && returns(slice, chord, change.other);
        return match (returns, is_held) {
            (true, _) => Ok(None),
            (false, true) => Ok(Some(ChangeInPlay { other: change.other | other.unwrap_or(0), ..change })),
            (false, false) => Err(Ruled::ChangeNotReturned),
        };
    }
    let struck = Struck::Here { earlier: is_on(Alternative::ChangeStruckEarlier).then_some(context) };
    let Some(stated) = stated_triads(slice, chord, struck) else { return Ok(None) };
    let fired = fires::is_on().then(|| fired_kind(slice, chord, struck)).flatten();
    if fires::is_on()
        && is_on(Alternative::ChangeSeventhQuality)
        && outside_triads_by(slice, chord, struck, false).is_none()
        && outside_triads(slice, chord, struck).is_some()
    {
        fires::print_chord("change_seventh_quality_opens", slice.start, chord);
    }
    if bass.attacked
        && let Err(ruled) = approach(context, bass)
    {
        if let Some(kind) = fired {
            fires::print_chord(&format!("{kind}_rules"), slice.start, chord);
        }
        return Err(ruled);
    }
    if let Some(kind) = fired {
        fires::print_chord(&format!("{kind}_opens"), slice.start, chord);
    }
    Ok(Some(ChangeInPlay { bass: bass.midi, from_start: false, other: stated.members }))
}

/// Names the setting through which alone the notes of the slice state another chord against the chord held, if
/// any: `change_rootless` (a triad that lacks the chord's root) or `change_struck_earlier`.
fn fired_kind(slice: &Slice, chord: Chord, struck: Struck) -> Option<&'static str> {
    if outside_triads(slice, chord, Struck::Here { earlier: None }).is_some() {
        return None;
    }
    match outside_triads(slice, chord, struck) {
        Some(_) => Some("change_struck_earlier"),
        None => Some("change_rootless"),
    }
}

/// How the bass before is read where the bass's line rests just before the bass (decision 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterRest {
    /// No note: a note entering after silence is approached by none, and a passing or neighbor tone is
    /// approached by step or from the same tone (B&S pp. 128–129).
    NoNote,
    /// The line's last note before the rest where the bass is struck again at its pitch, as a pedal point "may
    /// also contain rests" (KPA p. 211); otherwise no note.
    SamePitch,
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
        (_, AfterRest::NoNote) => None,
        (_, AfterRest::SamePitch) => {
            line_before(slices, index, bass).filter(|before| before.midi == bass.midi)
        }
    }
}

/// Returns why the bass struck where the notes state another chord is no passing or neighbor tone and no pedal
/// point, if it came to its pitch by neither step nor the same tone.
fn approach(context: &ChordSliceContext, bass: &SliceNote) -> Result<(), Ruled> {
    let (slices, index) = (context.slices, context.index);
    let after_rest = match sounded_under(context, bass) {
        true => AfterRest::SamePitch,
        false => {
            if fires::is_on() && bass_before(slices, index, bass, AfterRest::SamePitch).is_some() {
                fires::print_chord("pedal_rest_sounded_rules", context.slice.start, context.chord);
            }
            AfterRest::NoNote
        }
    };
    let before = bass_before(slices, index, bass, after_rest);
    let moved = before.map(|before| motion(&before, bass));
    let is_kept = matches!(moved, Some(Motion::Same | Motion::Step(_)));
    let rests = !matches!(previous_in_line(slices, index, bass), Adjacent::Note { .. });
    let step = match moved {
        Some(Motion::Step(direction)) => direction,
        _ => 0,
    };
    if is_kept {
        super::record::note(|| super::record::Event::Approach {
            at: index,
            by_step: step != 0,
            rests,
            before: before.map(|before| before.midi),
        });
    }
    match (is_kept, rests) {
        (true, _) => Ok(()),
        (false, true) => Err(Ruled::ChangeAfterRest),
        (false, false) => Err(Ruled::ChangeByLeap),
    }
}

/// Reports whether the bass's line sounded under the context's chord before it rested just before the bass: a
/// pedal point "starts out as a chord tone and only later becomes dissonant against the chords above it" (KPA
/// p. 198), so a bass struck again after a rest prolongs only a chord it sounded under, and only a chord whose root
/// it is: the bass of a pedal is "almost always the root of the basic chord" (Aldwell, Schachter and Cadwallader
/// 2019, p. 407), and a pedal "contains the root of the prolonged harmony" (Caplin 1998, p. 25).
/// A line that does not rest just before the bass sounded under it.
fn sounded_under(context: &ChordSliceContext, bass: &SliceNote) -> bool {
    if let Adjacent::Note { .. } = previous_in_line(context.slices, context.index, bass) {
        return true;
    }
    let is_root = pitch_class(context.chord.root) == pitch_class(bass.tpc);
    let sounded = match previous_across_rest(context.slices, context.index, bass, f64::INFINITY) {
        Adjacent::Note { slice, .. } => slice >= context.start,
        Adjacent::Silence | Adjacent::Beyond => false,
    };
    sounded && is_root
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
    let is_seventh =
        |note: &SliceNote| is_seventh_of(chord, note.tpc, is_on(Alternative::ChangeSeventhQuality));
    let is_outside = |note: &SliceNote| !is_member(note) && !is_seventh(note);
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

/// Returns whether the notes sounding in the slice, a note of them struck there, hold a whole triad of the members
/// of the seventh chord `chord` that lacks its root while no note of the root sounds, as the test of a change reads
/// them (decision 38). Such a triad states another chord, and so lets a new chord enter as a note outside the chord
/// held does (decision 20).
pub fn states_rootless(slice: &Slice, chord: Chord) -> bool {
    rootless_triads(slice, chord, Struck::Here { earlier: None }).is_some()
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
}

/// Returns the pitch classes of the members of every triad that the notes sounding in the slice state against
/// `chord`, as `states_another_chord` reads them, or `None` where they state none.
fn another_chord(slice: &Slice, chord: Chord, needs_struck: bool) -> Option<u16> {
    let struck = if needs_struck { Struck::Here { earlier: None } } else { Struck::Any };
    outside_triads(slice, chord, struck).map(|stated| stated.members)
}

/// Which notes outside the chord held may state another chord.
#[derive(Clone, Copy)]
enum Struck<'a> {
    /// Any note sounding, struck or held.
    Any,
    /// A note struck at the slice; with `earlier`, also a note struck since the chord's first slice and still
    /// sounding, where a note of the triad is struck at the slice (`listener_change_struck_earlier`).
    Here { earlier: Option<&'a ChordSliceContext<'a>> },
}

/// Reports whether the note, sounding at the context's slice, was struck at or after the chord's first slice.
fn struck_in_chord(context: &ChordSliceContext, note: &SliceNote) -> bool {
    let onset = onset_index(context.slices, context.index, note);
    onset >= context.start
        && context.slices[onset]
            .notes
            .iter()
            .any(|n| n.attacked && n.midi == note.midi && is_same_line(n, note))
}

/// Returns the triads that the notes sounding in the slice state against the chord held, as `another_chord` reads
/// them, with the triads within it that lack its root.
fn stated_triads(slice: &Slice, chord: Chord, struck: Struck) -> Option<Stated> {
    match (outside_triads(slice, chord, struck), rootless_triads(slice, chord, struck)) {
        (Some(a), Some(b)) => Some(Stated { members: a.members | b.members }),
        (a, b) => a.or(b),
    }
}

/// Returns the whole triads of members of a seventh chord that lack its root, where no note of the root sounds:
/// "neither root nor 7th can be omitted without losing the flavor of the seventh chord" (Kostka, Payne and Almén
/// 2023, p. 224), so E–G–B over E with C silent states E minor, not C major seventh without its root (decision
/// 38). The diminished triad on the chord's third, the leading-tone triad of V7 or the upper notes of a
/// diminished seventh chord, is no change (decision 11). Where a note must be struck, a note of the triad is.
fn rootless_triads(slice: &Slice, chord: Chord, struck: Struck) -> Option<Stated> {
    use Quality::*;
    let is_seventh_chord = matches!(
        chord.quality,
        DominantSeventh
            | MinorSeventh
            | MajorSeventh
            | DiminishedSeventh
            | HalfDiminishedSeventh
            | MinorMajorSeventh
    );
    let root_class = pitch_class(chord.root);
    if !is_seventh_chord || slice.notes.iter().any(|note| pitch_class(note.tpc) == root_class) {
        return None;
    }
    let third_class = chord.members().nth(1).map(pitch_class);
    let sounds = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let mut classes = 0u16;
    for root in &slice.notes {
        for &quality in &TRIADS {
            let members = quality.template().iter().map(|interval| root.tpc + interval);
            let set = members.clone().fold(0u16, |set, tpc| set | 1 << pitch_class(tpc));
            let is_leading = quality == Diminished && Some(pitch_class(root.tpc)) == third_class;
            let is_struck = match struck {
                Struck::Any => true,
                Struck::Here { .. } => {
                    slice.notes.iter().any(|n| n.attacked && set & 1 << pitch_class(n.tpc) != 0)
                }
            };
            if members.clone().all(sounds)
                && members.clone().all(|tpc| chord.member_index_enharmonic(tpc).is_some())
                && !is_leading
                && is_struck
            {
                classes |= set;
            }
        }
    }
    (classes != 0).then_some(Stated { members: classes })
}

/// Returns the triads with a note outside `chord` that the notes sounding in the slice state against it.
fn outside_triads(slice: &Slice, chord: Chord, struck: Struck) -> Option<Stated> {
    outside_triads_by(slice, chord, struck, is_on(Alternative::ChangeSeventhQuality))
}

/// Returns the triads with a note outside `chord` that the notes sounding in the slice state against it, as
/// `outside_triads` reads them, a seventh above the root counting as the chord's only where it makes a seventh
/// chord of a common quality where `by_quality` is set.
fn outside_triads_by(slice: &Slice, chord: Chord, struck: Struck, by_quality: bool) -> Option<Stated> {
    let needs_struck = matches!(struck, Struck::Here { .. });
    let is_seventh = |tpc: Tpc| is_seventh_of(chord, tpc, by_quality);
    let is_outside = |tpc: Tpc| chord.member_index_enharmonic(tpc).is_none() && !is_seventh(tpc);
    let struck_outside = is_outside;
    let struck_here =
        slice.notes.iter().any(|note| (note.attacked || !needs_struck) && struck_outside(note.tpc));
    // With `listener_change_struck_earlier`: a note outside the chord struck since its first slice and still
    // sounding, where the triad holds it and a note of the triad is struck here.
    let earlier: Vec<Tpc> = match struck {
        Struck::Here { earlier: Some(context) } if !struck_here => slice
            .notes
            .iter()
            .filter(|note| !note.attacked && struck_outside(note.tpc) && struck_in_chord(context, note))
            .map(|note| note.tpc)
            .collect(),
        _ => Vec::new(),
    };
    // With `listener_change_struck_earlier` at 2, not where the root of the chord held sounds beside the triad:
    // the notes struck are then the chord's own, over its root still heard.
    let root_class = pitch_class(chord.root);
    let root_beside = |set: u16| {
        is_on(Alternative::ChangeStruckApart)
            && set & 1 << root_class == 0
            && slice.notes.iter().any(|note| pitch_class(note.tpc) == root_class)
    };
    if !struck_here && earlier.is_empty() {
        return None;
    }
    let sounds = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let mut classes = 0u16;
    for root in &slice.notes {
        for &quality in &TRIADS {
            let members = quality.template().iter().map(|interval| root.tpc + interval);
            let completes = struck_here || {
                let set = members.clone().fold(0u16, |set, tpc| set | 1 << pitch_class(tpc));
                members.clone().any(|tpc| earlier.contains(&tpc))
                    && !root_beside(set)
                    && slice.notes.iter().any(|n| n.attacked && set & 1 << pitch_class(n.tpc) != 0)
            };
            let is_stated = members.clone().all(sounds) && members.clone().any(is_outside) && completes;
            if is_stated {
                classes |= members.fold(0, |set, tpc| set | 1 << pitch_class(tpc));
            }
        }
    }
    (classes != 0).then_some(Stated { members: classes })
}

/// Returns whether a pitch lies a minor or major seventh above the chord's root. With
/// `listener_change_seventh_quality`, only where the seventh makes, with the chord's triad, one of "the five most
/// common seventh-chord qualities", "major seventh, major-minor seventh, minor seventh, half-diminished seventh,
/// and (fully) diminished seventh" (Kostka, Payne and Almén 2023, p. 218): a seventh "occupies only a portion of
/// the chord's duration" of a seventh chord (p. 219). A major seventh over a minor, diminished or augmented triad
/// makes none, and a seventh chord has its own seventh among its members, so another seventh over it is a note
/// outside it.
fn is_seventh_of(chord: Chord, tpc: Tpc, by_quality: bool) -> bool {
    let (minor, major) = (pitch_class(chord.root - 2), pitch_class(chord.root + 5));
    let class = pitch_class(tpc);
    if !by_quality {
        return class == minor || class == major;
    }
    match chord.quality {
        Quality::Major => class == minor || class == major,
        Quality::Minor | Quality::Diminished => class == minor,
        _ => false,
    }
}
