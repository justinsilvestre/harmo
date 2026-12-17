//! The hooks of the chord layer, and what they receive. They see only the chord layer's state,
//! never a key.

use crate::engine::bass::{Bass, BassNote};
use crate::engine::layers::history::History;
use crate::engine::model::{ChordSegment, HeldBass};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;

/// Proposers receive every slice of the score and the index of the slice where a segment would open.
pub type ProposeChordsFn = fn(&[Slice], usize) -> Vec<Chord>;
/// Names chords proposed on a slice, each with how many of its best-fitting readings to keep as candidates
/// whatever the limit on candidates.
pub type KeepChordsFn = fn(&[Slice], usize, &[f64]) -> Vec<(Chord, usize)>;
/// Scoring hooks receive the context and the values of their rule's parameters.
pub type ChordSliceFn = fn(&ChordSliceContext, &[f64]) -> f32;
pub type ChordTransitionFn = fn(&ChordTransitionContext, &[f64]) -> f32;
pub type ChordCloseFn = fn(&ChordCloseContext, &[f64]) -> f32;
/// Returns a segment's bass evidence after it hears one more chord tone.
pub type BassFn = fn(Bass, &BassNote, &[f64]) -> Bass;
/// Returns the place of a chord hypothesis's last segment among rival readings, or `None` if it has none.
pub type ChordRivalFn = fn(&ChordRivalContext, &[f64]) -> Option<Rival>;

#[derive(Clone, Copy)]
pub enum ChordHook {
    /// Proposes chords that a new segment opening on this slice might have.
    Propose(ProposeChordsFn),
    /// Names chords proposed on this slice whose best readings stay candidates beyond the limit on candidates,
    /// as a chord that the notes at the onset do not yet spell fits the onset poorly.
    Keep(KeepChordsFn),
    /// Scores how well one slice fits a chord.
    Slice(ChordSliceFn),
    /// Scores opening a new chord segment after the previous one.
    Transition(ChordTransitionFn),
    /// Scores a chord segment once its extent is known.
    Close(ChordCloseFn),
    /// Decides a segment's bass note, and so its inversion, as the segment hears each chord tone.
    /// Bass hooks run in rule order, each on the evidence the previous one returned.
    Bass(BassFn),
    /// Hears rival bass notes for a segment, after the bass hooks have heard the same chord tone.
    /// The engine opens a rival as its own chord hypothesis once it differs from the bass,
    /// scored below the one that follows the bass by the hook's weight.
    /// The hypotheses that read the rival are held at the level its kind gives (`Bass::rival_kind`).
    BassRival(BassFn),
    /// Names rival chords for the same music.
    /// When the hook puts the last segment of the hypothesis that a new segment opens after in a group,
    /// the new segment also opens after the best hypothesis whose chord hypothesis's last segment
    /// is another member of the group, so that the rival chord stays in the search.
    Rival(ChordRivalFn),
}

impl ChordHook {
    pub fn kind(&self) -> &'static str {
        match self {
            ChordHook::Propose(_) => "chord_propose",
            ChordHook::Keep(_) => "chord_keep",
            ChordHook::Slice(_) => "chord_slice",
            ChordHook::Transition(_) => "chord_transition",
            ChordHook::Close(_) => "chord_close",
            ChordHook::Bass(_) => "chord_bass",
            ChordHook::BassRival(_) => "chord_bass_rival",
            ChordHook::Rival(_) => "chord_rival",
        }
    }
}

#[derive(Clone, Copy)]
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
    /// The texture the chord conditions read, where `Config::texture_entry` is set.
    pub texture: Option<SegmentTexture<'a>>,
}

/// The texture the chord conditions read (docs/design/listener-state.md, decision 37), with the slice where the
/// chord's segment began.
#[derive(Clone, Copy)]
pub struct SegmentTexture<'a> {
    pub analysis: &'a crate::score::texture::TextureAnalysis,
    pub segment_start: usize,
}

impl<'a> ChordSliceContext<'a> {
    /// Returns the context for scoring slice `index` of the score against a chord,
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
            texture: None,
        }
    }

    /// Returns the context for a slice of a segment that heard the given members before it.
    pub fn after_hearing(self, members_heard_before: u8) -> ChordSliceContext<'a> {
        ChordSliceContext { members_heard: self.members_heard | members_heard_before, ..self }
    }

    /// Returns the context for a slice of a segment that a held bass lies under.
    pub fn over(self, held_bass: Option<HeldBass>) -> ChordSliceContext<'a> {
        ChordSliceContext { held_bass, ..self }
    }

    /// Returns the context for a slice of a segment whose conditions read the texture.
    pub fn in_texture(self, texture: Option<SegmentTexture<'a>>) -> ChordSliceContext<'a> {
        ChordSliceContext { texture, ..self }
    }
}

/// Returns the members of the chord that sound in the slice, spelled as members,
/// one bit for each member in the order root, third, fifth, seventh.
pub fn members_sounding(chord: Chord, slice: &Slice) -> u8 {
    let member_bit =
        |note: &crate::score::slicing::SliceNote| chord.member_index(note.tpc).map_or(0, |m| 1 << m);
    slice.notes.iter().fold(0, |bits, note| bits | member_bit(note))
}

pub struct ChordTransitionContext<'a> {
    /// The chord segment being closed, or `None` at the start of the piece.
    pub previous: Option<&'a ChordSegment>,
    pub next: Chord,
    pub slice: &'a Slice,
    pub history: ChordHistory<'a>,
}

/// A segment's place among rival chords for the same music.
/// The engine only compares the group and member for equality:
/// two segments are rivals when they have the same group and different members.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rival {
    pub group: u64,
    pub member: u64,
    /// How far below its lead-in a new segment scores when it opens after this segment as the best rival,
    /// rather than after the best hypothesis.
    pub cost: f32,
    pub kind: RivalKind,
}

/// How the members of a rival group relate, which decides where a segment opened after the rival is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RivalKind {
    /// The members are rival readings of the same music, such as a triad and its seventh chord.
    /// A segment opened after the rival competes for the beam like any other.
    #[default]
    Reading,
    /// The members hear the music at two levels of detail, such as a brief chord heard as a harmony
    /// of its own or as part of a longer one.
    /// A segment opened after the rival begins a hypothesis at the other level of detail,
    /// kept beside the beam rather than in it (see `search::DetailConfig`).
    Detail,
}

impl RivalKind {
    /// Reads the kind from a rule parameter: 0 for `Reading`, any other value for `Detail`.
    pub fn from_param(value: f64) -> RivalKind {
        if value == 0.0 { RivalKind::Reading } else { RivalKind::Detail }
    }
}

impl Rival {
    pub fn is_rival_of(self, other: Rival) -> bool {
        self.group == other.group && self.member != other.member
    }
}

pub struct ChordRivalContext<'a> {
    pub segment: &'a ChordSegment,
    /// The slices covered by the segment so far.
    pub slices: &'a [Slice],
    /// The slice before the segment, if any.
    pub previous_slice: Option<&'a Slice>,
}

pub struct ChordCloseContext<'a> {
    pub segment: &'a ChordSegment,
    /// The slices covered by the segment.
    pub slices: &'a [Slice],
    /// The slice that opens the following segment, if any.
    pub next_slice: Option<&'a Slice>,
    /// The chord segments up to this one, most recent first, beginning with this segment.
    pub history: ChordHistory<'a>,
}

/// Read-only access to the chord segments preceding a transition, most recent first.
/// It gives only the chord layer's state.
pub type ChordHistory<'a> = History<'a, ChordSegment>;

impl<'a> ChordHistory<'a> {
    pub fn segments(self) -> impl Iterator<Item = ChordSegment> + 'a {
        let layers = self.layers;
        layers.chord.path_back(self.last).map(|id| layers.chord.get(id).unit)
    }
}
