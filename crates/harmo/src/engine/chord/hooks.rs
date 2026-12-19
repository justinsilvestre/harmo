//! The hooks of the chord layer, and what they receive. They see only the chord layer's state,
//! never a key.

use crate::engine::bass::{Bass, BassNote};
use crate::engine::model::HeldBass;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;

/// Proposers receive every slice of the score and the index of the slice where a segment would open.
pub type ProposeChordsFn = fn(&[Slice], usize, &[f64]) -> Vec<Chord>;
/// Returns a segment's bass evidence after it hears one more chord tone.
pub type BassFn = fn(Bass, &BassNote, &[f64]) -> Bass;

#[derive(Clone, Copy)]
pub enum ChordHook {
    /// Proposes chords that a new segment opening on this slice might have.
    Propose(ProposeChordsFn),
    /// Decides a segment's bass note, and so its inversion, as the segment hears each chord tone.
    /// Bass hooks run in rule order, each on the evidence the previous one returned.
    Bass(BassFn),
    /// Hears rival bass notes for a segment, after the bass hooks have heard the same chord tone.
    /// The engine opens a rival as its own chord hypothesis once it differs from the bass.
    /// The hypotheses that read the rival are held at the level its kind gives (`Bass::rival_kind`).
    BassRival(BassFn),
}

impl ChordHook {
    pub fn kind(&self) -> &'static str {
        match self {
            ChordHook::Propose(_) => "chord_propose",
            ChordHook::Bass(_) => "chord_bass",
            ChordHook::BassRival(_) => "chord_bass_rival",
        }
    }
}

pub struct ChordSliceContext<'a> {
    pub slice: &'a Slice,
    /// The slice after this one in the score, if any.
    pub next_slice: Option<&'a Slice>,
    /// Every slice of the score, for rules that weigh the musical context around this slice.
    pub slices: &'a [Slice],
    /// The index of this slice in `slices`.
    pub index: usize,
    pub chord: Chord,
    /// True when the slice opens the segment.
    pub is_opening: bool,
    /// The lowest note held on from the segment before while the chord above it changed, if any.
    pub held_bass: Option<HeldBass>,
    /// The chord members the segment has heard up to and including this slice,
    /// one bit for each member in the order root, third, fifth, seventh.
    pub members_heard: u8,
    /// The index of the chord's first slice: `index` unless `from` says otherwise.
    pub start: usize,
}

impl<'a> ChordSliceContext<'a> {
    /// Returns the context for judging slice `index` of the score against a chord,
    /// as if the segment had heard only the members that sound in this slice.
    pub fn at(slices: &'a [Slice], index: usize, chord: Chord, is_opening: bool) -> ChordSliceContext<'a> {
        let (slice, next_slice) = (&slices[index], slices.get(index + 1));
        let members_heard = members_sounding(chord, slice);
        ChordSliceContext {
            slice,
            next_slice,
            slices,
            index,
            chord,
            is_opening,
            held_bass: None,
            members_heard,
            start: index,
        }
    }

    /// Returns the context for a slice of a segment whose chord began at slice `start`.
    pub fn from(self, start: usize) -> ChordSliceContext<'a> {
        ChordSliceContext { start, ..self }
    }

    /// Returns the context for a slice of a segment that a held bass lies under.
    pub fn over(self, held_bass: Option<HeldBass>) -> ChordSliceContext<'a> {
        ChordSliceContext { held_bass, ..self }
    }
}

/// Returns the members of the chord that sound in the slice, spelled as members,
/// one bit for each member in the order root, third, fifth, seventh.
pub fn members_sounding(chord: Chord, slice: &Slice) -> u8 {
    let member_bit =
        |note: &crate::score::slicing::SliceNote| chord.member_index(note.tpc).map_or(0, |m| 1 << m);
    slice.notes.iter().fold(0, |bits, note| bits | member_bit(note))
}

/// How rival readings of a segment relate.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RivalKind {
    /// The rivals are readings of the same music, such as a triad and its seventh chord.
    #[default]
    Reading,
    /// The rivals hear the music at two levels of detail, such as a brief chord heard as a harmony
    /// of its own or as part of a longer one.
    Detail,
}

impl RivalKind {
    /// Reads the kind from a rule parameter: 0 for `Reading`, any other value for `Detail`.
    pub fn from_param(value: f64) -> RivalKind {
        if value == 0.0 { RivalKind::Reading } else { RivalKind::Detail }
    }
}
