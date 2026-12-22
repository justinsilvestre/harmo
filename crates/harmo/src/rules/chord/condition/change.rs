//! Where the chord changes (decision 9 of docs/design/listener-state.md): once the notes state another chord,
//! the reading that hears the chord before going on is ruled out, unless the other chord is a passing or
//! neighbor chord, "that involve[s] a passing or neighbor tone in the bass" (Burstein and Straus 2016, p. 330),
//! or lies over a pedal point (Kostka, Payne and Almén 2023, p. 210). A bass that comes to the other chord by
//! leap is neither, and where its line rests just before it, no note approaches it unless it is struck again at the
//! pitch its line rested on (`AfterRest`).
//! Where it came by step, or is held, a change is in play until the return of the chord before settles the other
//! as embellishing it (KPA pp. 137, 140). The bass may meanwhile move among the members of the chord before, since
//! inversions that "originate ... through bass arpeggiation" (KPA p. 115; p. 134) are one harmony, as KPA "do not
//! repeat the roman numeral when only the inversion changes" (p. 98). A bass that moves elsewhere, or moves as the
//! notes state a further chord, before the chord returns shows the other chord lies not between two statements of
//! the chord before. The other chord goes on
//! until the chord before returns, not only while all its notes sound: its notes may go on one at a time, as
//! "some (or all) of the chord tones may appear in succession" (B&S p. 125). The chord returns where no note of
//! the other chord outside it still sounds and a member of its own that the other lacks sounds, or where it sounds
//! complete over its root struck in the bass, whatever is suspended above (`arrives`).
//!
//! The notes may also state another chord at a chord's first slice. The chord has then not been stated, so the
//! other chord lies between no two statements of it; it may still be the chord heard, its arrival delayed by
//! accented embellishing tones: "the complete harmony might appear only when the embellishment resolves to the
//! chord tone" (B&S p. 285), as the cadential six-four's sixth and fourth resolve over the dominant's root
//! (KPA p. 135), and at a cadence the new chord "begins as soon as the tonic note is reached in the bass", the
//! notes above being suspensions or retardations (KPA pp. 198, 211). In each the embellishments resolve over the
//! chord's own bass. So a change is in play from the first slice until the chord returns as above, which settles the
//! chord, and the bass moving first to a note outside the chord, or as the notes state a further chord, rules the
//! chord out: it never arrived over its bass.
//! Whether the other chord is still stated is read from the notes sounding, struck or held, since a chord held
//! on has not given way to the one it embellished.

use super::Ruled;
use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChangeInPlay;
use crate::engine::search::listener::fires;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::nonchord_tone::{Motion, NonchordKind, NoteLine, motion};
use crate::score::lines::{Adjacent, onset_index, previous_across_rest, previous_in_line};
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
    let after = read(slice, chord, before)?;
    if before.is_some() || after.is_none() {
        return Ok(after);
    }
    let fired = fires::is_on().then(|| fired_kind(slice, chord)).flatten();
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
    let stated = is_stated_before(context.slices, context.index, chord);
    Ok(after.map(|change| ChangeInPlay { stated, ..change }))
}

/// Reports whether `chord` sounded whole (`is_complete`) at a slice within a quarter note before slice `index`, the
/// span within which decision 20 hears notes restate a chord: a chord that a passing or neighbor chord embellishes is
/// stated before it and after it (Kostka, Payne and Almén 2023, pp. 137, 140).
fn is_stated_before(slices: &[Slice], index: usize, chord: Chord) -> bool {
    let (before, from) = slices.split_at(index);
    let is_near = |slice: &&Slice| slice.start + slice.duration > from[0].start - 1.0 + 1e-9;
    before.iter().rev().take_while(is_near).any(|slice| is_complete(slice, chord))
}

/// Returns the change in play against `chord` once the notes of a slice after its first are heard, given the one in
/// play before it, or why they rule the chord out. How the bass came to a chord that the slice brings into play is
/// not judged here (`approach`).
fn read(slice: &Slice, chord: Chord, before: Option<ChangeInPlay>) -> Result<Option<ChangeInPlay>, Ruled> {
    let Some(bass) = slice.bass() else { return Ok(before) };
    let Some(change) = before else {
        let stated = stated_triads(slice, chord, Struck::Here);
        return Ok(stated.map(|stated| ChangeInPlay {
            bass: bass.midi,
            from_start: false,
            other: stated.members,
            stated: false,
        }));
    };
    let stated = stated_triads(slice, chord, Struck::Any).map(|stated| stated.members);
    if stated.is_none() && returns(slice, chord, change.other) || arrives(slice, chord, change.other) {
        return Ok(None);
    }
    let is_held = bass.midi == change.bass || !bass.attacked;
    let is_member = chord.member_index_enharmonic(bass.tpc).is_some();
    let states_further = stated.is_some_and(|stated| stated & !change.other != 0);
    if !is_held && (!is_member || states_further) {
        return Err(Ruled::ChangeNotReturned);
    }
    let bass = if is_held { change.bass } else { bass.midi };
    Ok(Some(ChangeInPlay { bass, other: change.other | stated.unwrap_or(0), ..change }))
}

/// Names the setting through which alone the notes of the slice state another chord against the chord held, if
/// any: `change_rootless` (a triad that lacks the chord's root).
fn fired_kind(slice: &Slice, chord: Chord) -> Option<&'static str> {
    outside_triads(slice, chord, Struck::Here).is_none().then_some("change_rootless")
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

/// Returns the slice from which a chord, `before`, heard from slice `start` with `change` in play when a history goes
/// on from it to `chord` at slice `opening`, is still unsettled there, if it is: the chord before is kept through
/// another chord only until the end the sources name for it (decision 9), its own return (`returns`), and a history
/// that goes on to another chord with the change still in play heard no such end. A passing or neighbor chord lies
/// between two statements of one harmony that it prolongs (Burstein and Straus 2016, pp. 330–331; Kostka, Payne and
/// Almén 2023, pp. 137, 140), a pedal point "finally ends up as a chord tone when the harmony is once more in
/// agreement with it" (KPA p. 210), and an embellishment at a chord's first slice delays it until "the embellishment
/// resolves to the chord tone" (B&S p. 285). The chord before returns in a chord opening with its root.
///
/// What is unsettled is the chord heard through the other chord, from where the other chord entered (`entered`):
/// before it, the notes stated the chord before without it, and nothing heard later takes that back. Where the
/// other chord sounded from the chord's first slice, the chord was never heard without it.
///
/// The other chord was no chord, and the chord before is settled, where its notes outside the chord before are
/// nonchord tones of it (`embellished`). Where the other chord sounded from the chord's first slice, the chord before
/// is settled too where its own notes all sounded there (`is_complete`): the embellishment delays a chord whose
/// "complete harmony might appear only when the embellishment resolves" (B&S p. 285), and a chord whose members
/// all sound has appeared, whatever other chord its notes also state.
///
/// A six-four chord that goes on to the dominant over its bass is settled too (`goes_to_its_dominant`).
pub fn unsettled_from(
    slices: &[Slice],
    (before, start, change): (Chord, usize, Option<ChangeInPlay>),
    (opening, chord): (usize, Chord),
) -> Option<usize> {
    let change = change?;
    let appeared = change.from_start && slices.get(start).is_some_and(|slice| is_complete(slice, before));
    let unsettled = pitch_class(chord.root) != pitch_class(before.root)
        && !appeared
        && !goes_to_its_dominant(slices, (before, start), (chord, opening))
        && !embellished(slices, (before, start, change), opening);
    unsettled.then(|| entered(slices, (before, start), opening))
}

/// Reports whether a major or minor triad, heard from slice `start`, began with its fifth in the bass, and `next`,
/// opening at slice `opening` over that same fifth, is the major triad or dominant seventh chord on it. The triad is
/// then a cadential six-four, which needs no return to be settled: it "stands for the V that it is delaying" (Kostka,
/// Payne and Almén 2023, p. 286), a dominant in root position (p. 135).
fn goes_to_its_dominant(
    slices: &[Slice],
    (triad, start): (Chord, usize),
    (next, opening): (Chord, usize),
) -> bool {
    let fifth = pitch_class(triad.root + 1);
    let is_dominant =
        matches!(next.quality, Quality::Major | Quality::DominantSeventh) && pitch_class(next.root) == fifth;
    let over_fifth = |slice: &Slice| slice.bass().is_some_and(|bass| pitch_class(bass.tpc) == fifth);
    let begins = slices[start..opening.min(slices.len())].iter().find(|slice| slice.bass().is_some());
    matches!(triad.quality, Quality::Major | Quality::Minor)
        && is_dominant
        && begins.is_some_and(over_fifth)
        && slices.get(opening).is_some_and(over_fifth)
}

/// Reports whether every member of `chord` sounds in the slice: root, third and fifth of a triad, and root, third
/// and seventh of a seventh chord, whose fifth may be left out, since "neither root nor 7th can be omitted without
/// losing the flavor of the seventh chord" (Kostka, Payne and Almén 2023, p. 224).
fn is_complete(slice: &Slice, chord: Chord) -> bool {
    let sounds = |member: Tpc| slice.notes.iter().any(|note| pitch_class(note.tpc) == pitch_class(member));
    let members: Vec<Tpc> = chord.members().collect();
    let needed: &[usize] = if members.len() > 3 { &[0, 1, 3] } else { &[0, 1, 2] };
    needed.iter().all(|&at| members.get(at).is_some_and(|&member| sounds(member)))
}

/// Returns the slice at which the change in play at slice `opening`, against `chord` heard from slice `start`,
/// entered, read from the notes as `enter` and `follow` read them (`first`, `read`): at the chord's first slice where
/// the notes there state another chord, otherwise at the last slice where a note struck states one after the chord
/// had returned or had not yet been left. Where the notes show no change in play by the opening, the change is taken to have
/// entered at the chord's first slice.
fn entered(slices: &[Slice], (chord, start): (Chord, usize), opening: usize) -> usize {
    let mut in_play: Option<ChangeInPlay> = None;
    let mut at = start;
    for (index, slice) in slices.iter().enumerate().take(opening.min(slices.len())).skip(start) {
        let after = match index == start {
            true => first(slice, chord),
            false => read(slice, chord, in_play).unwrap_or(in_play),
        };
        if in_play.is_none() && after.is_some() {
            at = index;
        }
        in_play = after;
    }
    if in_play.is_some() { at } else { start }
}

/// Reports whether the other chord that `change` holds in play against `chord`, heard from slice `start` up to the
/// slice `opening` where a history goes on to another chord, was only the chord's own embellishment: each note
/// sounding in that span whose pitch class is the other chord's and lies outside `chord` is a nonchord tone of a
/// kind the sources name by how its line approaches and leaves it, left by the opening at the latest (Kostka, Payne
/// and Almén 2023, p. 186, table of nonchord tones; `NoteLine::kind`). The notes of a chord "may combine with
/// nonchord tones" above it, so that the chord heard is the one they embellish (KPA p. 185). A passing or neighbor
/// chord, by contrast, is one "that involve[s] a passing or neighbor tone in the bass" (Burstein and Straus 2016,
/// p. 330), a chord that prolongs the chord before only once that chord returns; so a bass outside the chord is an
/// embellishment of it only as a passing or neighbor tone on a weaker beat or part of a beat than both the chord's
/// first slice and the opening, which it leads into: passing and neighbor tones are as a rule unaccented, falling
/// between the chords they connect (KPA pp. 186–187, 195; B&S pp. 128–129).
fn embellished(
    slices: &[Slice],
    (chord, start, change): (Chord, usize, ChangeInPlay),
    opening: usize,
) -> bool {
    let Some(until) = slices.get(opening).map(|slice| slice.start) else { return false };
    let is_outside = |note: &SliceNote| {
        change.other & (1 << pitch_class(note.tpc)) != 0
            && chord.member_index_enharmonic(note.tpc).is_none()
            && !is_seventh_of(chord, note.tpc)
    };
    let accent = |index: usize| slices[index].metric_level;
    let mut judged: Vec<(usize, SliceNote)> = Vec::new();
    for index in start..opening.min(slices.len()) {
        for (place, note) in slices[index].notes.iter().enumerate().filter(|(_, note)| is_outside(note)) {
            let onset = onset_index(slices, index, note);
            if place == 0 && (onset < start || accent(onset) >= accent(start).min(accent(opening))) {
                return false;
            }
            if judged.iter().any(|(at, seen)| *at == onset && same_line_note(seen, note)) {
                continue;
            }
            judged.push((onset, *note));
            let struck = slices[onset].notes.iter().find(|n| same_line_note(n, note)).unwrap_or(note);
            let line = NoteLine::heard_until(slices, onset, struck, until);
            let kind = line.kind(onset < start, false);
            let is_kind = match place {
                0 => matches!(kind, Some(NonchordKind::PassingTone | NonchordKind::NeighboringTone)),
                _ => kind.is_some(),
            };
            if !is_kind {
                return false;
            }
        }
    }
    true
}

/// Reports whether two notes are one pitch in one line.
fn same_line_note(a: &SliceNote, b: &SliceNote) -> bool {
    a.midi == b.midi && a.part == b.part && a.voice == b.voice
}

/// Returns the change in play at a chord's first slice: where the notes sounding there state another chord.
pub fn enter(context: &ChordSliceContext) -> Option<ChangeInPlay> {
    first(context.slice, context.chord)
}

/// Returns the change in play against `chord` that the notes of its first slice bring in.
fn first(slice: &Slice, chord: Chord) -> Option<ChangeInPlay> {
    let bass = slice.bass()?;
    let other = another_chord(slice, chord, false)?;
    Some(ChangeInPlay { bass: bass.midi, from_start: true, other, stated: false })
}

/// Returns whether the notes of the slice bring `chord` back after the other chord, whose members' pitch
/// classes are `other`: no note of the other chord outside `chord` still sounds, and a member of `chord` that
/// the other chord lacks sounds. A note the two share does not tell them apart, so it brings neither back.
fn returns(slice: &Slice, chord: Chord, other: u16) -> bool {
    let class = |note: &SliceNote| 1u16 << pitch_class(note.tpc);
    let is_member = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_some();
    let is_seventh = |note: &SliceNote| is_seventh_of(chord, note.tpc);
    let is_outside = |note: &SliceNote| !is_member(note) && !is_seventh(note);
    let lingers = slice.notes.iter().any(|note| is_outside(note) && other & class(note) != 0);
    let comes_back = slice.notes.iter().any(|note| is_member(note) && other & class(note) == 0);
    !lingers && comes_back
}

/// Returns whether `chord` comes back complete over its root struck in the bass, with a member struck that the other
/// chord, whose members' pitch classes are `other`, lacks, though a note of the other chord may still sound above: a
/// chord "begins as soon as the tonic note is reached in the bass", the notes held over it being suspensions or
/// retardations (Kostka, Payne and Almén 2023, p. 198).
fn arrives(slice: &Slice, chord: Chord, other: u16) -> bool {
    let is_new = |note: &SliceNote| {
        note.attacked
            && chord.member_index_enharmonic(note.tpc).is_some()
            && other & (1 << pitch_class(note.tpc)) == 0
    };
    let root_struck =
        slice.bass().is_some_and(|bass| bass.attacked && pitch_class(bass.tpc) == pitch_class(chord.root));
    root_struck && is_complete(slice, chord) && slice.notes.iter().any(is_new)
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
    rootless_triads(slice, chord, Struck::Here).is_some()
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
    let struck = if needs_struck { Struck::Here } else { Struck::Any };
    outside_triads(slice, chord, struck).map(|stated| stated.members)
}

/// Which notes outside the chord held may state another chord.
#[derive(Clone, Copy)]
enum Struck {
    /// Any note sounding, struck or held.
    Any,
    /// A note struck at the slice.
    Here,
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
                Struck::Here => slice.notes.iter().any(|n| n.attacked && set & 1 << pitch_class(n.tpc) != 0),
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
    let needs_struck = matches!(struck, Struck::Here);
    let is_seventh = |tpc: Tpc| is_seventh_of(chord, tpc);
    let is_outside = |tpc: Tpc| chord.member_index_enharmonic(tpc).is_none() && !is_seventh(tpc);
    let struck_here = slice.notes.iter().any(|note| (note.attacked || !needs_struck) && is_outside(note.tpc));
    if !struck_here {
        return None;
    }
    let sounds = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let mut classes = 0u16;
    for root in &slice.notes {
        for &quality in &TRIADS {
            let members = quality.template().iter().map(|interval| root.tpc + interval);
            let is_stated = members.clone().all(sounds) && members.clone().any(is_outside);
            if is_stated {
                classes |= members.fold(0, |set, tpc| set | 1 << pitch_class(tpc));
            }
        }
    }
    (classes != 0).then_some(Stated { members: classes })
}

/// Returns whether a pitch lies a minor or major seventh above the chord's root.
fn is_seventh_of(chord: Chord, tpc: Tpc) -> bool {
    let (minor, major) = (pitch_class(chord.root - 2), pitch_class(chord.root + 5));
    let class = pitch_class(tpc);
    class == minor || class == major
}
