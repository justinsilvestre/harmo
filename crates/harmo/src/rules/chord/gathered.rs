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
//! A root that moves down a step to the seventh is not left: the seventh is then approached by "the passing tone figure",
//! within its chord (Kostka, Payne and Almén 2023, p. 220).

use crate::pitch::{Tpc, pitch_class};
use crate::score::lines::is_same_line;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;

/// The widest step, in semitones.
const STEP: i32 = 2;

const ROOT: usize = 0;
const FIFTH: usize = 2;
const SEVENTH: usize = 3;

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
        let last = last_heard((slices, at), chord, member, is_member);
        last.is_some_and(|last| last >= first)
    };
    (first..=last).any(|at| needed.iter().all(|&member| is_heard(at, member)))
}

/// Returns the last slice up to `index` at which a member of a chord sounded, by the pitches that `is_member` accepts, where
/// it is still heard at `index`: where it sounds there, or some line that sounded it has not left it since.
fn last_heard(
    (slices, index): (&[Slice], usize),
    chord: Chord,
    member: usize,
    is_member: impl Fn(Tpc) -> bool,
) -> Option<usize> {
    let sounding = |at: usize| slices[at].notes.iter().filter(|note| is_member(note.tpc));
    let last = (0..=index).rev().find(|&at| sounding(at).next().is_some())?;
    let seventh = chord.members().nth(SEVENTH).filter(|_| member == ROOT);
    let is_left = |note: &SliceNote| {
        let mut struck = slices[last + 1..=index].iter().flat_map(|slice| &slice.notes);
        struck.any(|next| {
            let to_seventh = next.midi < note.midi && seventh == Some(next.tpc);
            next.attacked && is_same_line(next, note) && !to_seventh && is_step(note, next)
        })
    };
    sounding(last).any(|note| !is_left(note)).then_some(last)
}

fn is_step(note: &SliceNote, next: &SliceNote) -> bool {
    (1..=STEP).contains(&(next.midi - note.midi).abs())
}
