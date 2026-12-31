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

use super::RuledBy;
use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChangeInPlay;
use crate::engine::search::listener::fires;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::score::lines::{Adjacent, previous_across_rest, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// The metric level of a beat (`score::meter`).
const BEAT: u8 = 2;

/// A whole step, in semitones.
const WHOLE_STEP: i32 = 2;

/// The triads, by quality.
const TRIADS: [Quality; 4] = [Quality::Major, Quality::Minor, Quality::Diminished, Quality::Augmented];

/// Another chord that the notes state while a chord goes on: a triad that sounds whole at a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChordStated {
    pub chord: Chord,
    pub notes: HeardNotes,
    /// The note struck there that tells it from the chord that goes on, where the rule asks for one: a note outside that
    /// chord, or for a triad within a seventh chord whose root is silent, any note of the triad.
    pub struck: Option<HeardNote>,
}

impl ChordStated {
    pub fn notes(&self) -> impl Iterator<Item = HeardNote> + '_ {
        self.notes.iter().chain(self.struck)
    }
}

/// Another chord that the notes state, over a bass that comes to it as neither a passing or neighbor tone nor a pedal
/// point does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangeOver {
    pub other: ChordStated,
    /// The bass struck there.
    pub bass: HeardNote,
    /// The note before in the bass's line: the one it leaps from, or for `RuledBy::ChangeAfterRest`, the last before the
    /// rest, if there is one.
    pub before: Option<HeardNote>,
}

impl ChangeOver {
    pub fn notes(&self) -> Vec<HeardNote> {
        self.other.notes().chain([self.bass]).chain(self.before).collect()
    }
}

/// The bass moves on from under another chord before the chord returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotReturned {
    /// The change in play before the slice, as the interpretation holds it: `engine::chord::change::stated`
    /// finds the chords that the notes stated.
    pub change: ChangeInPlay,
    /// The bass struck at the slice, at another pitch than that under the change.
    pub bass: HeardNote,
    pub away: Away,
}

/// How the notes at a slice show that a chord has not returned after another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Away {
    /// They state another chord still.
    Stated(ChordStated),
    /// This note of the other chord, outside the chord, still sounds.
    Lingers(HeardNote),
    /// No member of the chord sounds that the other lacks.
    NothingReturns,
}

impl NotReturned {
    pub fn notes(&self) -> Vec<HeardNote> {
        let away: Vec<HeardNote> = match &self.away {
            Away::Stated(stated) => stated.notes().collect(),
            Away::Lingers(note) => vec![*note],
            Away::NothingReturns => Vec::new(),
        };
        [self.bass].into_iter().chain(away).collect()
    }
}

/// Returns the change in play after the context's slice, given the one in play before it, or why the notes
/// rule the chord out.
pub fn follow(
    context: &ChordSliceContext,
    before: Option<ChangeInPlay>,
) -> Result<Option<ChangeInPlay>, RuledBy> {
    let (slice, chord, at) = (context.slice, context.chord, At(context.slices, context.index));
    let Some(bass) = slice.bass() else { return Ok(before) };
    if let Some(change) = before {
        let stated = stated_triads(at, chord, Struck::Any);
        let is_held = bass.midi == change.bass || !bass.attacked;
        let away = match stated {
            Some(stated) => Some(Away::Stated(stated.first)),
            None => away(at, chord, change.other),
        };
        return match (away, is_held) {
            (None, _) => Ok(None),
            (Some(_), true) => Ok(Some(ChangeInPlay {
                other: change.other | stated.map_or(0, |stated| stated.members),
                ..change
            })),
            (Some(away), false) => {
                Err(RuledBy::ChangeNotReturned(NotReturned { change, bass: at.bass(), away }))
            }
        };
    }
    let Some(stated) = stated_triads(at, chord, Struck::Here) else { return Ok(None) };
    if outside_triads(at, chord, Struck::Here).is_none() && figure_leaps_from_root(context) {
        return Ok(None);
    }
    let fired = fires::is_on().then(|| fired_kind(at, chord)).flatten();
    if bass.attacked
        && let Err(ruled) = approach(context, bass, stated.first)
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

/// Reports whether the slice's bass is a note of a figure that rose from the chord's root in the same beat: the root sounded
/// lowest since the chord began, the bass lies more than a step above it, and a note sounding above the root there is held on.
/// The root is then the bass still, and the other notes of the figure are "inner voices that are simply filling in the
/// chords" (Kostka, Payne and Almén 2023, p. 115), so its silence states no triad without it.
fn figure_leaps_from_root(context: &ChordSliceContext) -> bool {
    let (slices, now) = (context.slices, context.slice);
    let Some(bass) = now.bass().filter(|_| now.metric_level < BEAT) else { return false };
    let is_on_beat = |at: &usize| slices[*at].metric_level >= BEAT || slices[*at].is_held_over(BEAT);
    let onset = (context.start..context.index).rev().find(is_on_beat).unwrap_or(context.start);
    let is_root = |note: &SliceNote| pitch_class(note.tpc) == pitch_class(context.chord.root);
    slices[onset..context.index].iter().any(|slice| {
        let is_held = |note: &SliceNote| {
            !note.attacked && note.midi > bass.midi && slice.notes.iter().any(|root| root.midi == note.midi)
        };
        slice.bass().is_some_and(|led| is_root(led) && bass.midi > led.midi + WHOLE_STEP)
            && now.notes.iter().any(is_held)
    })
}

/// Names the setting through which alone the notes of the slice state another chord against the chord held, if
/// any: `change_rootless` (a triad that lacks the chord's root).
fn fired_kind(at: At, chord: Chord) -> Option<&'static str> {
    outside_triads(at, chord, Struck::Here).is_none().then_some("change_rootless")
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
) -> Option<HeardNote> {
    match (previous_in_line(slices, index, bass), after_rest) {
        (Adjacent::Note { slice, index }, _) => Some(HeardNote::at(slices, (slice, index))),
        (_, AfterRest::NoNote) => None,
        (_, AfterRest::SamePitch) => {
            line_before(slices, index, bass).filter(|before| before.note(slices).midi == bass.midi)
        }
    }
}

/// Returns why the bass struck where the notes state another chord, `other`, is no passing or neighbor tone and no pedal
/// point, if it came to its pitch by neither step nor the same tone.
fn approach(context: &ChordSliceContext, bass: &SliceNote, other: ChordStated) -> Result<(), RuledBy> {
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
    let moved = before.map(|before| motion(before.note(slices), bass));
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
            before: before.map(|before| before.note(slices).midi),
        });
    }
    let over = |before| ChangeOver { other, bass: At(slices, index).bass(), before };
    match (is_kept, rests) {
        (true, _) => Ok(()),
        (false, true) => Err(RuledBy::ChangeAfterRest(over(line_before(slices, index, bass)))),
        (false, false) => Err(RuledBy::ChangeByLeap(over(before))),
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
fn line_before(slices: &[Slice], index: usize, bass: &SliceNote) -> Option<HeardNote> {
    match previous_across_rest(slices, index, bass, f64::INFINITY) {
        Adjacent::Note { slice, index } => Some(HeardNote::at(slices, (slice, index))),
        Adjacent::Silence | Adjacent::Beyond => None,
    }
}

/// Returns the change in play at a chord's first slice: where the notes sounding there state another chord.
pub fn enter(context: &ChordSliceContext) -> Option<ChangeInPlay> {
    let bass = context.slice.bass()?;
    let stated = outside_triads(At(context.slices, context.index), context.chord, Struck::Any)?;
    Some(ChangeInPlay { bass: bass.midi, from_start: true, other: stated.members })
}

/// Returns another chord that the notes state at the context's slice, as the rule finds it that begins a change there or
/// goes on with one: the first, where there are several. Given whether a change was in play before the slice.
pub fn stated_at(context: &ChordSliceContext, has_change: bool) -> Option<ChordStated> {
    let at = At(context.slices, context.index);
    let stated = match (context.is_opening, has_change) {
        (true, _) => outside_triads(at, context.chord, Struck::Any),
        (false, true) => stated_triads(at, context.chord, Struck::Any),
        (false, false) => stated_triads(at, context.chord, Struck::Here),
    };
    stated.map(|stated| stated.first)
}

/// Returns how the notes of the slice show that `chord` has not come back after the other chord, whose members' pitch
/// classes are `other`, or `None` where they bring it back: no note of the other chord outside `chord` still sounds, and a member of `chord` that
/// the other chord lacks sounds. A note the two share does not tell them apart, so it brings neither back.
fn away(at: At, chord: Chord, other: u16) -> Option<Away> {
    let slice = at.slice();
    let class = |note: &SliceNote| 1u16 << pitch_class(note.tpc);
    let is_member = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_some();
    let is_seventh = |note: &SliceNote| is_seventh_of(chord, note.tpc);
    let is_outside = |note: &SliceNote| !is_member(note) && !is_seventh(note);
    if let Some(note) = at.find(|note| is_outside(note) && other & class(note) != 0) {
        return Some(Away::Lingers(note));
    }
    let comes_back = slice.notes.iter().any(|note| is_member(note) && other & class(note) == 0);
    (!comes_back).then_some(Away::NothingReturns)
}

/// Returns whether the notes sounding in the slice state a chord other than `chord`: a note outside it is
/// struck, and the notes sounding hold a whole triad, as spelled, with a note outside it. A seventh above the
/// chord's root counts as no note outside it, since a seventh heard for part of the chord, member or passing,
/// changes no chord (Kostka, Payne and Almén 2023, p. 219), and the leading-tone triad it makes with the upper
/// notes of a dominant is no change of chord either (p. 102; decision 11).
pub fn states_another_chord(slice: &Slice, chord: Chord) -> bool {
    outside_triads(At(std::slice::from_ref(slice), 0), chord, Struck::Here).is_some()
}

/// Returns whether the notes sounding in the slice, struck or held, hold a whole triad, as spelled, with a note
/// outside `chord`, as `states_another_chord` reads them.
pub fn sounds_another_chord(slice: &Slice, chord: Chord) -> bool {
    outside_triads(At(std::slice::from_ref(slice), 0), chord, Struck::Any).is_some()
}

/// A slice, by its place among those of the score.
#[derive(Clone, Copy)]
struct At<'a>(&'a [Slice], usize);

impl<'a> At<'a> {
    fn slice(self) -> &'a Slice {
        &self.0[self.1]
    }

    fn find(self, is_it: impl Fn(&SliceNote) -> bool) -> Option<HeardNote> {
        HeardNote::find(self.0, self.1, is_it)
    }

    fn bass(self) -> HeardNote {
        HeardNote::lowest(self.0, self.1).expect("a bass sounds there")
    }

    /// Returns the triad if each of its notes sounds, as spelled.
    fn whole(self, triad: Chord) -> Option<HeardNotes> {
        HeardNotes::all(triad.members(), |tpc| self.find(|note| note.tpc == tpc)).ok()
    }
}

/// The triads the notes sounding in a slice state against a chord.
#[derive(Clone, Copy, Debug)]
struct Stated {
    /// The pitch classes of the members of all of them, as a set of bits.
    members: u16,
    /// The first of them.
    first: ChordStated,
}

impl Stated {
    /// Joins those found, in their order.
    fn all(each: impl Iterator<Item = ChordStated>) -> Option<Stated> {
        let members =
            |stated: &ChordStated| stated.chord.members().fold(0, |set, tpc| set | 1 << pitch_class(tpc));
        let one = |first: ChordStated| Stated { members: members(&first), first };
        each.map(one).reduce(|all, next| Stated { members: all.members | next.members, ..all })
    }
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
fn stated_triads(at: At, chord: Chord, struck: Struck) -> Option<Stated> {
    match (outside_triads(at, chord, struck), rootless_triads(at, chord, struck)) {
        (Some(a), Some(b)) => Some(Stated { members: a.members | b.members, ..a }),
        (a, b) => a.or(b),
    }
}

/// Returns the whole triads of members of a seventh chord that lack its root, where no note of the root sounds:
/// "neither root nor 7th can be omitted without losing the flavor of the seventh chord" (Kostka, Payne and Almén
/// 2023, p. 224), so E–G–B over E with C silent states E minor, not C major seventh without its root (decision
/// 38). The diminished triad on the chord's third, the leading-tone triad of V7 or the upper notes of a
/// diminished seventh chord, is no change (decision 11). Neither is a triad that a figure states on its way up from the root
/// (`figure_leaps_from_root`). Where a note must be struck, a note of the triad is.
fn rootless_triads(at: At, chord: Chord, struck: Struck) -> Option<Stated> {
    use Quality::*;
    let slice = at.slice();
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
    let stated = |triad: Chord| {
        let is_leading = triad.quality == Diminished && Some(pitch_class(triad.root)) == third_class;
        let is_within = triad.members().all(|tpc| chord.member_index_enharmonic(tpc).is_some());
        if is_leading || !is_within {
            return None;
        }
        let notes = at.whole(triad)?;
        let is_member =
            |note: &SliceNote| triad.members().any(|tpc| pitch_class(tpc) == pitch_class(note.tpc));
        let struck = match struck {
            Struck::Any => None,
            Struck::Here => Some(at.find(|note| note.attacked && is_member(note))?),
        };
        Some(ChordStated { chord: triad, notes, struck })
    };
    Stated::all(triads_on(slice).filter_map(stated))
}

/// Returns every triad on a note sounding in the slice.
fn triads_on(slice: &Slice) -> impl Iterator<Item = Chord> + '_ {
    slice.notes.iter().flat_map(|root| TRIADS.map(|quality| Chord::new(root.tpc, quality)))
}

/// Returns the triads with a note outside `chord` that the notes sounding in the slice state against it.
fn outside_triads(at: At, chord: Chord, struck: Struck) -> Option<Stated> {
    let is_seventh = |tpc: Tpc| is_seventh_of(chord, tpc);
    let is_outside = |tpc: Tpc| chord.member_index_enharmonic(tpc).is_none() && !is_seventh(tpc);
    // Where any note may tell, one of the triad does.
    let struck = match struck {
        Struck::Any if !at.slice().notes.iter().any(|note| is_outside(note.tpc)) => return None,
        Struck::Any => None,
        Struck::Here => Some(at.find(|note| note.attacked && is_outside(note.tpc))?),
    };
    let stated = |triad: Chord| {
        let notes = at.whole(triad).filter(|_| triad.members().any(is_outside))?;
        Some(ChordStated { chord: triad, notes, struck })
    };
    Stated::all(triads_on(at.slice()).filter_map(stated))
}

/// Returns whether a pitch lies a minor or major seventh above the chord's root.
fn is_seventh_of(chord: Chord, tpc: Tpc) -> bool {
    let (minor, major) = (pitch_class(chord.root - 2), pitch_class(chord.root + 5));
    let class = pitch_class(tpc);
    class == minor || class == major
}
