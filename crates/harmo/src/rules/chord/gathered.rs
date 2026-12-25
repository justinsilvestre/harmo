//! Whether notes that sound one after another belong to one chord: whether each is still heard as the next comes in.
//!
//! The notes of a chord "may appear in succession, with chord skips (leaps from one chord tone to another)", and are then
//! taken "as if they were played at the same time" (Burstein and Straus 2016, p. 125). What tells such a note from an
//! ornament is how its line goes on:
//! - **A note left by leap** stays heard beside the note leapt to: in a polyphonic melody "we hear important connections not
//!   just from one tone to the next but also among tones that are not immediately consecutive", and a note left by leap is
//!   answered by the note a step from it (Aldwell, Schachter and Cadwallader 2019, p. 367).
//! - **A note left by step** gives way to the next: "a pitch may be ornamental if it is closely followed by another pitch a
//!   step or half-step away", and only the notes not so followed "determine the tonal implications of the passage"
//!   (Bharucha's anchoring principle, in Temperley 2001, p. 152).
//!
//! A step to a metrically weaker note leaves the question open, since an unaccented embellishing tone comes "on a weaker beat
//! or part of the beat" than the chord tone it embellishes (Burstein and Straus 2016, p. 128). And a root that moves down
//! a step to the seventh is not left: the seventh is then approached by "the passing tone figure", within its chord
//! (Kostka, Payne and Almén 2023, p. 220).

use crate::pitch::{Tpc, pitch_class};
use crate::score::lines::is_same_line;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// The widest step, in semitones.
const STEP: i32 = 2;

const ROOT: usize = 0;
const FIFTH: usize = 2;
const SEVENTH: usize = 3;

/// Which steps leave a note behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftBy {
    /// Any step.
    AnyStep,
    /// A step to a note at least as strong in the metre, which is no unaccented ornament.
    StrongStep,
}

/// Returns the members without which a seventh chord or an augmented triad is not heard, by their places from the root:
/// "neither root nor 7th can be omitted" (Kostka, Payne and Almén 2023, p. 224), and an augmented triad without its raised
/// fifth is the major triad. Any other chord is held without any one of its members.
pub fn indispensable(quality: Quality) -> &'static [usize] {
    use Quality::*;
    match quality {
        DominantSeventh
        | MinorSeventh
        | MajorSeventh
        | DiminishedSeventh
        | HalfDiminishedSeventh
        | MinorMajorSeventh => &[ROOT, SEVENTH],
        Augmented => &[FIFTH],
        _ => &[],
    }
}

/// Reports whether the members that identify a chord were gathered into one sonority within a span: whether at some slice of
/// it all are still heard, each having sounded in it. The perfect fifth may be left out (Kostka, Payne and Almén 2023,
/// pp. 82, 121).
pub fn is_gathered(slices: &[Slice], (first, last): (usize, usize), chord: Chord) -> bool {
    let members: Vec<Tpc> = chord.members().collect();
    let root = pitch_class(chord.root);
    let is_perfect_fifth = |tpc: Tpc| (pitch_class(tpc) + 12 - root) % 12 == 7;
    let needed: Vec<usize> =
        (0..members.len()).filter(|&member| member != FIFTH || !is_perfect_fifth(members[member])).collect();

    let is_heard = |at: usize, member: usize| {
        let is_member = |tpc: Tpc| pitch_class(tpc) == pitch_class(members[member]);
        let last = last_heard((slices, at), chord, member, is_member, LeftBy::AnyStep);
        last.is_some_and(|last| last >= first)
    };
    (first..=last).any(|at| needed.iter().all(|&member| is_heard(at, member)))
}

/// Returns the last slice up to `index` at which a member of a chord sounded, by the pitches that `is_member` accepts, where
/// it is still heard at `index`: where it sounds there, or some line that sounded it has not left it since.
pub fn last_heard(
    (slices, index): (&[Slice], usize),
    chord: Chord,
    member: usize,
    is_member: impl Fn(Tpc) -> bool,
    left_by: LeftBy,
) -> Option<usize> {
    let sounding = |at: usize| slices[at].notes.iter().filter(|note| is_member(note.tpc));
    let last = (0..=index).rev().find(|&at| sounding(at).next().is_some())?;
    let seventh = chord.members().nth(SEVENTH).filter(|_| member == ROOT);
    let is_left = |note: &SliceNote| {
        let mut struck = slices[last + 1..=index].iter().flat_map(|slice| &slice.notes);
        struck.any(|next| {
            let to_seventh = next.midi < note.midi && seventh == Some(next.tpc);
            next.attacked && is_same_line(next, note) && !to_seventh && leaves(note, next, left_by)
        })
    };
    sounding(last).any(|note| !is_left(note)).then_some(last)
}

fn leaves(note: &SliceNote, next: &SliceNote, left_by: LeftBy) -> bool {
    let is_strong = left_by == LeftBy::AnyStep || next.onset_level >= note.onset_level;
    is_strong && (1..=STEP).contains(&(next.midi - note.midi).abs())
}
