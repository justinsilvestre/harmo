//! Whether the notes rule a chord out: a note outside the chord that no figure of embellishment explains,
//! judged as the chord's segment goes on.
//!
//! A nonchord tone is classed by how its own line approaches and leaves it (Kostka, Payne and Almén 2023,
//! p. 186; `nonchord_tone`), and it embellishes a tone of the harmony: a passing tone fills the space between
//! two chord tones and a neighbor tone leaves a chord tone and returns to it (Burstein and Straus 2016,
//! p. 129), an accented embellishment resolves to the chord tone (p. 285), and "a decorative tone cannot
//! decorate another decorative tone" (Condit-Schultz et al. 2018, p. 69; p. 68, rule 1). So a note outside
//! the chord that follows, in its own line and within the chord's segment, another note outside it, is not
//! heard as embellishing that chord. Kostka, Payne and Almén let the two tones a passing tone connects be
//! nonchord tones themselves (2023, p. 187), as in a run of passing tones that fills a fourth, and let the
//! preparation of a suspension be one (p. 195), and Condit-Schultz et al. allow two passing tones in a row
//! (p. 69, rule 4g), and a neighbor group sounds two nonchord tones in a row round one tone (Kostka, Payne
//! and Almén 2023, p. 207); those readings are kept. A tone struck again in another octave continues itself.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::pitch::{Tpc, letter_index, pitch_class};
use crate::rules::chord::nonchord_tone::{Motion, NonchordKind, NoteLine};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::score::lines::{Adjacent, onset_index, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};

/// Why a note contradicts a chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Contradiction {
    /// The note is no nonchord tone of a kind the sources name.
    NoKind,
    /// The note follows, in its line and within the chord's segment, another note outside the chord.
    DecoratesDecoration,
    /// The note follows, in its line and within the chord's segment, a free anticipation of a chord that has not come.
    UnansweredAnticipation,
}

impl Contradiction {
    pub fn name(self) -> &'static str {
        match self {
            Contradiction::NoKind => "no kind",
            Contradiction::DecoratesDecoration => "decorates a nonchord tone",
            Contradiction::UnansweredAnticipation => "anticipates no chord",
        }
    }
}

/// Returns why a sounding note outside the context's chord contradicts it, if it does, for a segment that
/// began at slice `segment_start`. `line` is the note's line at the context's slice, and `kind` the kind of
/// nonchord tone it makes there (`nonchord_kind`). A note whose line goes on past the look-ahead without being
/// left is not yet judged, since how it is left decides its kind.
/// A note approached and left by leap is taken as a free anticipation, judged when its line moves on
/// (`leaves_unanswered_anticipation`), and a note that enters after silence and is left by step as an
/// appoggiatura: the sources class a tone by its approach and name none for a line that enters, so either
/// reading is kept.
pub fn contradiction(
    context: &ChordSliceContext,
    segment_start: usize,
    line: &NoteLine,
    kind: Option<NonchordKind>,
) -> Option<Contradiction> {
    let is_free_anticipation =
        matches!((line.approach(), line.departure()), (Motion::Leap(_), Motion::Leap(_)));
    let enters_and_steps = matches!((line.approach(), line.departure()), (Motion::Silence, Motion::Step(_)));
    let kind = kind
        .or(is_free_anticipation.then_some(NonchordKind::Anticipation))
        .or(enters_and_steps.then_some(NonchordKind::Appoggiatura));
    let Some(kind) = kind else {
        return (line.departure() != Motion::Beyond).then_some(Contradiction::NoKind);
    };
    let note = line.note();
    let (slices, index) = (context.slices, context.index);
    let Adjacent::Note { slice: at, index: before } = previous_in_line(slices, index, &note) else {
        return None;
    };
    let antecedent = slices[at].notes[before];
    let is_within = onset_index(slices, at, &antecedent) >= segment_start;
    let is_outside = context.chord.member_index_enharmonic(antecedent.tpc).is_none();
    let is_restruck = antecedent.midi.rem_euclid(12) == note.midi.rem_euclid(12);
    let is_exempt = matches!(kind, NonchordKind::PedalPoint | NonchordKind::NeighborGroup);
    if !is_within || !is_outside || is_restruck || is_exempt {
        return None;
    }
    let continues_run = kind == NonchordKind::PassingTone && is_passing(slices, at, &antecedent, context);
    (!continues_run).then_some(Contradiction::DecoratesDecoration)
}

/// Returns whether the notes within a quarter note of the slice state no chord, as the measures define it
/// (`thin_texture`): no moment there sounds more than two pitch classes and together they hold no complete
/// chord. Analyses of nonchord tones in "melodies alone are arbitrary", and with two lines "the chords are
/// necessarily incomplete" (Kostka, Payne and Almén 2023, pp. 213, 153), so there the notes contradict no chord.
pub fn states_no_chord(slices: &[Slice], index: usize) -> bool {
    let at = slices[index].start;
    let is_near = |slice: &&Slice| slice.start < at + 1.0 && slice.start + slice.duration > at - 1.0;
    let (before, from) = slices.split_at(index);
    let near = before.iter().rev().take_while(is_near).chain(from.iter().take_while(is_near));
    let (mut union, mut is_sparse, mut sounds) = (0u16, true, false);
    for slice in near {
        let classes = pitch_classes(slice, |_| true);
        union |= classes;
        is_sparse &= classes.count_ones() <= crate::score::thin_texture::MOST_SOUNDING_TOGETHER;
        sounds |= classes != 0;
    }
    sounds && is_sparse && !crate::score::thin_texture::states_chord(union)
}

/// Returns whether a note struck at the context's slice leaves, within the chord's segment, a note outside the
/// chord approached and left by leap. Such a note is a free anticipation only where it belongs to the next
/// chord (Kostka, Payne and Almén 2023, pp. 186, 209), so the chord must have changed by the time its line moves
/// on; where the segment goes on, it anticipated nothing.
pub fn leaves_unanswered_anticipation(
    context: &ChordSliceContext,
    segment_start: usize,
    note: &SliceNote,
) -> bool {
    let (slices, index) = (context.slices, context.index);
    if !note.attacked {
        return false;
    }
    let Adjacent::Note { slice: at, index: before } = previous_in_line(slices, index, note) else {
        return false;
    };
    let antecedent = slices[at].notes[before];
    let onset = onset_index(slices, at, &antecedent);
    let is_restruck = antecedent.midi.rem_euclid(12) == note.midi.rem_euclid(12);
    if onset < segment_start || is_restruck || context.chord.member_index_enharmonic(antecedent.tpc).is_some()
    {
        return false;
    }
    let line = NoteLine::of(slices, onset, &antecedent);
    matches!((line.approach(), line.departure()), (Motion::Leap(_), Motion::Leap(_)))
}

/// Returns whether a note, sounding in slice `at`, is a passing tone against the context's chord.
fn is_passing(slices: &[Slice], at: usize, note: &SliceNote, context: &ChordSliceContext) -> bool {
    let line = NoteLine::of(slices, at, note);
    line.kind(false, false) == Some(NonchordKind::PassingTone)
        && context.chord.member_index_enharmonic(note.tpc).is_none()
}

/// The fewest pitch classes of a chord that must sound for the notes to support it, where the texture states
/// a chord at all (`is_unsupported`).
pub const SUPPORT_MEMBERS: usize = 2;

/// How soon, in quarter notes, the notes must support a chord after a slice that does not: a passing or
/// neighbor chord may be left inside the chord around it (Burstein and Straus 2016, pp. 330–331), and the
/// measures count it so where it lasts a quarter note or less.
const BRIEF: f64 = 1.0;

/// Returns whether the notes leave the context's chord without support at its slice: once the notes outside
/// it are set aside, what remains holds fewer than `members` of its pitch classes, or fewer than are set aside,
/// at the slice and at every slice where a note is struck within a quarter note after it, or neither its root
/// nor its third: without its root the chord "might be heard" as another (Kostka, Payne and Almén 2023,
/// p. 121), and without root and third its upper members state another triad.
/// Embellishing tones "may be ignored" in identifying the harmony (Burstein and Straus 2016, p. 128).
/// Where an accented dissonance delays the harmony, "the complete harmony might appear only when the
/// embellishment resolves" (p. 285), and a brief passing or neighbor chord may be heard inside the chord around it.
/// Where fewer than three pitch classes sound, the notes state no chord and leave several open
/// (Kostka, Payne and Almén 2023, pp. 153, 213), so they leave every chord supported.
pub fn is_unsupported(context: &ChordSliceContext, members: usize) -> bool {
    let (slices, index) = (context.slices, context.index);
    let supports = |slice: &Slice| {
        let classes = pitch_classes(slice, |_| true);
        let held = pitch_classes(slice, |tpc| context.chord.member_index_enharmonic(tpc).is_some());
        let outside = (classes & !held).count_ones();
        let is_majority = held.count_ones() >= outside;
        let lower = context.chord.members().take(2).fold(0u16, |bits, tpc| bits | 1 << pitch_class(tpc));
        let has_lower = held & lower != 0;
        classes.count_ones() < 3 || (held.count_ones() as usize >= members && is_majority && has_lower)
    };
    if members == 0 || supports(&slices[index]) {
        return false;
    }
    let until = slices[index].start + BRIEF;
    let later = slices.iter().skip(index + 1).take_while(|slice| slice.start <= until);
    !later.filter(|slice| slice.notes.iter().any(|note| note.attacked)).any(supports)
}

/// Returns whether the notes have not stated the chord of a segment begun at slice `segment_start`, heard up
/// to the look-ahead past the context's slice. A chord is stated where its root and its seventh, if it has
/// one, have sounded since the segment began, and no other member is missing while the same letter has
/// sounded altered in its place within the segment so far, as F♯ in place of the third of D minor. The third or fifth of a triad or seventh chord
/// may be left out (Kostka, Payne and Almén 2023, pp. 121, 224), but "neither root nor 7th can be omitted
/// without losing the flavor of the seventh chord" (p. 224), and an incomplete triad without its root "might be
/// heard not as an inverted triad but as a root-position triad" (p. 121). Where no slice since the segment
/// began sounds three pitch classes, the notes state no chord and leave several open (pp. 153, 213), so they
/// leave every chord stated. The root and seventh must have sounded as spelled.
pub fn is_unstated(context: &ChordSliceContext, segment_start: usize) -> bool {
    let slices = context.slices;
    let until = slices[context.index].start + LOOK_AHEAD;
    let heard = slices.iter().enumerate().skip(segment_start).take_while(|(_, slice)| slice.start <= until);
    let (mut sounded, mut letters, mut spelled, mut is_thin) = (0u16, Vec::new(), Vec::new(), true);
    for (at, slice) in heard {
        spelled.extend(slice.notes.iter().map(|note| note.tpc));
        let classes = pitch_classes(slice, |_| true);
        sounded |= classes;
        is_thin &= classes.count_ones() < 3;
        if at <= context.index {
            letters.extend(slice.notes.iter().map(|note| note.tpc));
        }
    }
    let is_sounded = |tpc: Tpc| sounded & 1 << pitch_class(tpc) != 0;
    let is_altered = |tpc: Tpc| {
        letters.iter().any(|&heard| letter_index(heard) == letter_index(tpc) && !is_sounded_same(heard, tpc))
    };
    let missing = context.chord.members().enumerate().any(|(member, tpc)| {
        let is_required = member == 0 || member == 3;
        let is_absent = match is_required {
            true => !spelled.contains(&tpc),
            false => !is_sounded(tpc),
        };
        is_absent && (is_required || is_altered(tpc))
    });
    missing && !is_thin
}

fn is_sounded_same(a: Tpc, b: Tpc) -> bool {
    pitch_class(a) == pitch_class(b)
}

/// Returns the pitch classes of the slice's notes whose spelling passes `keep`, one bit each.
fn pitch_classes(slice: &Slice, keep: impl Fn(Tpc) -> bool) -> u16 {
    slice
        .notes
        .iter()
        .filter(|note| keep(note.tpc))
        .fold(0, |bits, note| bits | 1 << note.midi.rem_euclid(12))
}

/// Returns the pitch classes of the notes that point away from the chord `before` at slice `index`, one bit
/// each: the notes outside it sounding there, or struck within a quarter note after it. A new chord enters by
/// its own notes (Burstein and Straus 2016, p. 125), so it must hold one of these.
pub fn notes_pointing_away(slices: &[Slice], index: usize, before: crate::theory::chord::Chord) -> u16 {
    let slice = &slices[index];
    let until = slice.start + BRIEF;
    let later = slices[index + 1..].iter().take_while(|later| later.start < until);
    let struck_later = later.flat_map(|later| later.notes.iter().filter(|note| note.attacked));
    let notes = slice.notes.iter().chain(struck_later);
    let outside = notes.filter(|note| before.member_index_enharmonic(note.tpc).is_none());
    outside.fold(0, |bits, note| bits | 1 << note.midi.rem_euclid(12))
}

/// Returns whether the notes at slice `index` point away from the chord `before` held up to it, so that a new
/// chord may enter there: a note outside that chord is struck there or within a quarter note after it, as the
/// next notes of an arpeggio or the resolution of an accented embellishment may first show the new chord, or
/// the lowest note is struck there on another pitch class than the lowest before it while a note outside the
/// chord sounds or is that lowest note. Where the notes state no chord, any chord may enter. Otherwise, where
/// every note sounding belongs to the chord held, nothing in them asks for a new chord: arpeggiated or doubled
/// notes of the chord held are heard as that chord (Burstein and Straus 2016, p. 125), an incomplete sonority is
/// heard as the chord before it identifies (Kostka, Payne and Almén 2023, p. 122), and embellishing tones are
/// classed against a chord already heard (p. 185). A new bass among the chord's own notes restates the chord
/// over another bass, an answer of its bass question (KPA p. 134), not a new chord.
pub fn points_to_new_chord(slices: &[Slice], index: usize, before: crate::theory::chord::Chord) -> bool {
    if index == 0 || states_no_chord(slices, index) {
        return true;
    }
    let slice = &slices[index];
    let lowest = |slice: &Slice| slice.notes.first().map(|note| note.midi.rem_euclid(12));
    let bass_struck = slice.notes.first().is_some_and(|note| note.attacked);
    let sounds_outside = slice.notes.iter().any(|note| before.member_index_enharmonic(note.tpc).is_none());
    if bass_struck && lowest(slice) != lowest(&slices[index - 1]) && sounds_outside {
        return true;
    }
    let until = slice.start + BRIEF;
    let soon = slices[index..].iter().take_while(|later| later.start < until);
    let mut struck = soon.flat_map(|later| later.notes.iter().filter(|note| note.attacked));
    struck.any(|note| before.member_index_enharmonic(note.tpc).is_none())
}
