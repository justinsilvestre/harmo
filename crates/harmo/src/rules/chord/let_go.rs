//! Whether a seventh chord has let go of its root or seventh, and which triad it then goes on as (decision 65 of
//! docs/design/listener-state.md).
//!
//! What tells is how the line that sounded the member went on:
//! - **By step, the member is gone.** A seventh "almost always resolves down by step" (Kostka, Payne and Almén 2023, p. 219),
//!   and the note it moves to takes its place. The same goes for a root.
//! - **By leap, or into a rest, it is still heard.** The notes of a broken chord are taken "as if they were played at the same
//!   time" (Burstein and Straus 2016, p. 125).
//! - **Through an ornament of the chord, it is still heard:** a passing or neighbor tone on "a weaker beat or part of the
//!   beat" than the member, which goes on by step to a chord tone (Burstein and Straus 2016, p. 128).
//! - **Where it sounds again before the chord ends, it never left.**
//!
//! A chord that pulls toward a goal, a dominant or diminished seventh or a leading-tone seventh, keeps its seventh until it
//! ends: "the succession V–V7 is usually labeled simply as a V7" (Burstein and Straus 2016, p. 168).

use crate::pitch::{Tpc, pitch_class};
use crate::rules::function::vocabulary::interpret;
use crate::rules::grounds::HeardNote;
use crate::score::lines::{Adjacent, next_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;
use crate::theory::label::equivalence::is_leading_tone_family;

/// The widest step, in semitones.
const STEP: i32 = 2;

/// The most passing tones in a row between two chord tones: two fill a fourth, the widest space between neighboring notes of a
/// triad (Kostka, Payne and Almén 2023, p. 187).
const PASSING_TONES: usize = 2;

const ROOT: usize = 0;
const SEVENTH: usize = 3;

/// The step by which a line left a member of a chord: the note that sounded it last, where it last sounds, and the one
/// that took its place, where it is struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeftByStep {
    pub from: HeardNote,
    pub to: HeardNote,
}

/// What a seventh chord has let go of. At least one is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LetGo {
    pub root: Option<LeftByStep>,
    pub seventh: Option<LeftByStep>,
}

impl LetGo {
    /// The steps that left the chord's root and seventh.
    pub fn steps(&self) -> impl Iterator<Item = LeftByStep> + use<> {
        self.root.into_iter().chain(self.seventh)
    }
}

/// Returns what the seventh chord of a reading has let go of at slice `now`, if anything, given the span of the music heard
/// over which the chord lasts.
pub fn let_go(slices: &[Slice], span: (usize, usize), now: usize, label: &Label) -> Option<LetGo> {
    let chord = label.chord();
    if chord.quality.triad().is_none() || pulls_toward_a_goal(label) {
        return None;
    }
    let left = |member: usize| left_by_step(slices, span, now, (chord, chord.members().nth(member)?));
    let let_go = LetGo { root: left(ROOT), seventh: left(SEVENTH) };
    (let_go.root.is_some() || let_go.seventh.is_some()).then_some(let_go)
}

/// Returns the triad that a reading's seventh chord goes on as once it has let go of its root or seventh, in the key and
/// function of the reading, over the reading's bass, or where that is gone, over the lowest note sounding in `slice`. A chord
/// that has let go of both, or whose lowest note is no member of the triad, goes on as none.
pub fn goes_on_as(label: &Label, let_go: &LetGo, slice: &Slice) -> Option<Label> {
    let chord = label.chord();
    let triad = match (let_go.root, let_go.seventh) {
        (None, Some(_)) => Chord::new(chord.root, chord.quality.triad()?),
        (Some(_), None) => upper_triad(chord)?,
        _ => return None,
    };
    let is_member = |tpc: &Tpc| triad.member_index_enharmonic(*tpc).is_some();
    let lowest = || slice.bass().map(|note| note.tpc);
    let bass = Some(label.bass()).filter(is_member).or_else(lowest).filter(is_member)?;
    let functions = interpret(label.key, triad);
    let function = functions.iter().find(|function| function.tonicized == label.tonicized)?;
    Some(Label::new(function.key, function.tonicized, triad, bass))
}

/// Returns the triad of a seventh chord's third, fifth and seventh.
pub fn upper_triad(chord: Chord) -> Option<Chord> {
    let quality = match chord.quality {
        Quality::MinorSeventh => Quality::Major,
        Quality::MajorSeventh | Quality::HalfDiminishedSeventh => Quality::Minor,
        Quality::MinorMajorSeventh => Quality::Augmented,
        _ => return None,
    };
    Some(Chord::new(chord.members().nth(1)?, quality))
}

fn pulls_toward_a_goal(label: &Label) -> bool {
    matches!(label.quality, Quality::DominantSeventh | Quality::DiminishedSeventh)
        || is_leading_tone_family(label)
}

/// Returns the step by which the member was left, where it sounded in the span before slice `now`, every line that sounded it
/// last left it by step for no ornament of the chord, and it sounds neither at `now` nor again in the span.
fn left_by_step(
    slices: &[Slice],
    (first, last): (usize, usize),
    now: usize,
    (chord, member): (Chord, Tpc),
) -> Option<LeftByStep> {
    let sounding = |slice: usize| {
        let notes = slices[slice].notes.iter().enumerate();
        notes.filter(move |(_, note)| pitch_class(note.tpc) == pitch_class(member))
    };
    let sounds = |slice: &usize| sounding(*slice).next().is_some();
    if (now..=last).any(|slice| sounds(&slice)) {
        return None;
    }
    let from = (first..now).rev().find(sounds)?;
    let step = |(place, note): (usize, &SliceNote)| match next_in_line(slices, from, note, f64::INFINITY) {
        Adjacent::Note { slice, index } => {
            let next = slices[slice].notes[index];
            let is_left = is_step(note, &next) && !is_ornament(slices, chord, note, (slice, &next));
            let heard = |at| HeardNote::at(slices, at);
            is_left.then(|| LeftByStep { from: heard((from, place)), to: heard((slice, index)) })
        }
        Adjacent::Silence | Adjacent::Beyond => None,
    };
    let steps: Option<Vec<LeftByStep>> = sounding(from).map(step).collect();
    steps?.first().copied()
}

/// Reports whether `next`, struck in the slice as `note` ends, is an ornament of the chord that leaves `note` heard: it falls
/// on a weaker beat and goes on by step to a member.
fn is_ornament(slices: &[Slice], chord: Chord, note: &SliceNote, (slice, next): (usize, &SliceNote)) -> bool {
    next.onset_level < note.onset_level && goes_on_to_member(slices, chord, (slice, next))
}

/// Reports whether a note outside the chord, struck in the slice, moves by step to a member, by itself or through further
/// passing tones.
fn goes_on_to_member(slices: &[Slice], chord: Chord, (slice, note): (usize, &SliceNote)) -> bool {
    let is_member = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_some();
    let (mut at, mut note) = (slice, *note);
    for _ in 0..PASSING_TONES {
        let Adjacent::Note { slice, index } = next_in_line(slices, at, &note, f64::INFINITY) else {
            return false;
        };
        let next = slices[slice].notes[index];
        if is_member(&note) || !is_step(&note, &next) {
            return false;
        }
        if is_member(&next) {
            return true;
        }
        (at, note) = (slice, next);
    }
    false
}

fn is_step(note: &SliceNote, next: &SliceNote) -> bool {
    (1..=STEP).contains(&(next.midi - note.midi).abs())
}
