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
//! Two steps leave no note behind, since they stay within the chord:
//! - **To an ornament of the chord**, a passing or neighbor tone on "a weaker beat or part of the beat" than the note, which
//!   goes on by step to a chord tone: passing tones "fill in the space between two different chord tones" (Burstein and Straus
//!   2016, p. 128).
//! - **From the root down to the seventh**, which is then approached by "the passing tone figure" (Kostka, Payne and Almén
//!   2023, p. 220).

use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::change::sounds_another_chord;
use crate::score::lines::{Adjacent, is_same_line, next_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// The widest step, in semitones.
const STEP: i32 = 2;

/// The most passing tones in a row between two chord tones: two fill a fourth, the widest space between neighboring notes of a
/// triad (Kostka, Payne and Almén 2023, p. 187).
const PASSING_TONES: usize = 2;

const ROOT: usize = 0;
const THIRD: usize = 1;
const FIFTH: usize = 2;
const SEVENTH: usize = 3;

/// A chord whose notes are looked for in succession in the music heard.
struct Gathering<'a> {
    slices: &'a [Slice],
    chord: Chord,
    members: Vec<Tpc>,
}

/// Reports whether what sounds in a slice speaks against a chord whose notes sound elsewhere: whether it states another chord
/// in full, or is one note alone that lies outside the chord. Where several notes sound that state no chord, they leave the
/// harmony open: "more than one good solution is possible" (Kostka, Payne and Almén 2023, p. 131).
pub fn speaks_against(slice: &Slice, chord: Chord) -> bool {
    let is_outside = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_none();
    let is_lone_outside = slice.is_single_line() && slice.notes.iter().any(is_outside);
    is_lone_outside || sounds_another_chord(slice, chord)
}

/// Reports whether the members that identify a chord were gathered into one sonority within a span of the music heard:
/// whether at some slice of it all are still heard, each having sounded in it.
pub fn is_gathered(slices: &[Slice], (first, last): (usize, usize), chord: Chord) -> bool {
    let gathering = Gathering { slices, chord, members: chord.members().collect() };
    let needed = gathering.needed();
    (first..=last).any(|at| needed.iter().all(|&member| gathering.is_heard(member, (first, at))))
}

impl Gathering<'_> {
    /// Returns the members that must be heard together, by their places from the root. A chord's perfect fifth may be left out
    /// (Kostka, Payne and Almén 2023, pp. 82, 121). So may a dominant seventh's third, where "neither root nor 7th" may (p.
    /// 224), and a diminished seventh chord's fifth: no other chord has its root, third and seventh.
    fn needed(&self) -> Vec<usize> {
        let class = |member: usize| pitch_class(self.members[member]);
        let is_perfect = |fifth: usize| (class(fifth) + 12 - class(ROOT)) % 12 == 7;
        match self.chord.quality {
            Quality::DominantSeventh => vec![ROOT, SEVENTH],
            Quality::DiminishedSeventh => vec![ROOT, THIRD, SEVENTH],
            _ => (0..self.members.len()).filter(|&member| member != FIFTH || !is_perfect(member)).collect(),
        }
    }

    /// Reports whether a member that sounded since slice `first` is still heard at slice `at`: whether it sounds there, or some
    /// line that sounded it last has not left it since.
    fn is_heard(&self, member: usize, (first, at): (usize, usize)) -> bool {
        let is_member = |note: &&SliceNote| pitch_class(note.tpc) == pitch_class(self.members[member]);
        let sounding = |slice: usize| self.slices[slice].notes.iter().filter(is_member);
        let Some(last) = (first..=at).rev().find(|&slice| sounding(slice).next().is_some()) else {
            return false;
        };
        sounding(last).any(|note| !(last + 1..=at).any(|slice| self.leaves(note, slice)))
    }

    /// Reports whether the line of `note` leaves it behind in the slice.
    fn leaves(&self, note: &SliceNote, slice: usize) -> bool {
        let seventh =
            self.members.get(SEVENTH).filter(|_| pitch_class(note.tpc) == pitch_class(self.chord.root));
        let to_seventh = |next: &SliceNote| next.midi < note.midi && seventh == Some(&next.tpc);
        let is_ornament =
            |next: &SliceNote| next.onset_level < note.onset_level && self.goes_on_to_member(slice, next);
        let mut struck = self.slices[slice].notes.iter().filter(|next| next.attacked);
        struck.any(|next| {
            is_same_line(next, note) && is_step(note, next) && !to_seventh(next) && !is_ornament(next)
        })
    }

    /// Reports whether a note outside the chord, struck in the slice, moves by step to a member, by itself or through further
    /// passing tones.
    fn goes_on_to_member(&self, slice: usize, note: &SliceNote) -> bool {
        let is_member = |note: &SliceNote| self.chord.member_index_enharmonic(note.tpc).is_some();
        let (mut at, mut note) = (slice, *note);
        for _ in 0..PASSING_TONES {
            let Adjacent::Note { slice, index } = next_in_line(self.slices, at, &note, f64::INFINITY) else {
                return false;
            };
            let next = self.slices[slice].notes[index];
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
}

fn is_step(note: &SliceNote, next: &SliceNote) -> bool {
    (1..=STEP).contains(&(next.midi - note.midi).abs())
}
