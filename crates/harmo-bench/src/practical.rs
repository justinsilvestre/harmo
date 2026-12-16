//! The practical verdict: how a reading's label at a frame stands against an expert's, as docs/measures.md defines.
//! A label that is not the expert's is judged by what the sources say of each way it differs: a difference of
//! notation only, another answer to a question they leave open, a difference they settle only by a tendency,
//! or one that nothing in them accounts for.
//! An unexplained label is not known to be wrong: the category is a ceiling on what is wrong.
//!
//! Every verdict is decided by the experts' labels, the notes of the score and cited rules of labelling.
//! The engine's scores and margins take no part. The verdict is for reports only: no rule uses it.

pub mod chord;
pub mod counts;
pub mod key;
pub mod kind;
pub mod layers;
pub mod sample;
pub mod tally;

use super::equivalence::detail::JudgedReading;
use super::equivalence::{Credit, ExpertView};
use chord::{ChordPlace, ChordVerdict, chord_verdict};
use harmo::score::frames::LabelRuns;
use key::{KeyVerdict, key_verdict};
use serde::Serialize;

pub use kind::{KINDS, Kind};

/// The five categories of the headline, best first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize)]
pub enum Category {
    /// An expert of the piece gives exactly this label.
    Right,
    /// The label names what an expert's label names, written another way.
    Rewritten,
    /// The label gives another answer to a question that the sources leave open, where the notes allow it.
    Defensible,
    /// The label differs from every expert's in a way that the sources settle only by a tendency:
    /// they say which reading is more usual, not that the other is wrong.
    Tendency,
    /// None of the above: a difference that no source accounts for, or one contrary to what they fix.
    Unexplained,
}

pub const CATEGORIES: [Category; 5] =
    [Category::Right, Category::Rewritten, Category::Defensible, Category::Tendency, Category::Unexplained];

/// How many of `CATEGORIES`, from the first, are acceptable.
pub const ACCEPTABLE: usize = 3;

impl Category {
    pub fn name(self) -> &'static str {
        match self {
            Category::Right => "right",
            Category::Rewritten => "written differently",
            Category::Defensible => "defensible",
            Category::Tendency => "tendency",
            Category::Unexplained => "unexplained",
        }
    }

    /// Reports whether a label of this category is acceptable: right, written differently or defensible.
    pub fn is_acceptable(self) -> bool {
        (self as usize) < ACCEPTABLE
    }
}

/// What the sources say of one way in which a label differs from an expert's.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Nature {
    /// The two labels say the same thing by different conventions of notation.
    Notation,
    /// The two labels answer a question that the sources leave open, and the notes allow either answer.
    Open,
    /// The sources say which of the two is more usual, not that the other is wrong.
    Tendency,
    /// No source supports the relation between the two.
    Unsourced,
}

impl Nature {
    /// Returns the category of a label whose only difference from the expert's is of this nature.
    pub fn category(self) -> Category {
        match self {
            Nature::Notation => Category::Rewritten,
            Nature::Open => Category::Defensible,
            Nature::Tendency => Category::Tendency,
            Nature::Unsourced => Category::Unexplained,
        }
    }
}

/// A reading judged against an expert's, its runs of equal labels found with it (`JudgedReading::span_at`).
pub struct ReadingRuns<'a> {
    pub reading: &'a JudgedReading<'a>,
}

/// An expert's analysis with the runs of its equal labels.
pub struct ExpertRuns<'a> {
    pub view: &'a ExpertView<'a>,
    pub runs: &'a LabelRuns,
}

/// The refinements of the rules that a judged sample tried, each of which can be left out,
/// so that the sample in tools/practical/fresh.json can be drawn again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Refinements {
    /// A label whose key and chord both differ, each in a way that one relation accounts for, is unexplained.
    pub joint_unexplained: bool,
    /// The relative key and a respelling of the key are judged by their relation where the chord is the expert's.
    pub related_keys: bool,
    /// Another chord that fits the notes of the span must fit those of the frame itself as well.
    pub fit_at_frame: bool,
}

impl Refinements {
    pub const NONE: Refinements =
        Refinements { joint_unexplained: false, related_keys: false, fit_at_frame: false };
    /// The refinements in use: the judged sample kept all three.
    pub const ADOPTED: Refinements =
        Refinements { joint_unexplained: true, related_keys: true, fit_at_frame: true };
    /// The refinements tried, each alone, with the name of the group of frames that each moves.
    pub const TRIED: [(&'static str, Refinements); 3] = [
        (
            "trial: key and chord, each defensible",
            Refinements { joint_unexplained: true, ..Refinements::NONE },
        ),
        ("trial: relative or respelled key", Refinements { related_keys: true, ..Refinements::NONE }),
        (
            "trial: chord that does not fit at the moment",
            Refinements { fit_at_frame: true, ..Refinements::NONE },
        ),
    ];
}

/// Returns the kind of a label that a relation on the whole label credits, by the relation's nature.
pub fn credited_kind(credit: Credit) -> Kind {
    match credit {
        Credit::Exact => Kind::Exact,
        credit => match credit.nature() {
            Nature::Notation => Kind::Equivalent,
            Nature::Open | Nature::Tendency => Kind::Open,
            Nature::Unsourced => Kind::Unsourced,
        },
    }
}

/// Returns how the reading's label at the frame stands against the expert's,
/// or `None` where the expert gives no label.
/// A relation on the whole label decides it where it makes the label right or written differently; otherwise
/// the better of that relation and the relations of the key and the chord, each judged on its own.
pub fn kind_against(
    expert: &ExpertRuns,
    judged: &ReadingRuns,
    place: &ChordPlace,
    refinements: Refinements,
) -> Option<Kind> {
    let frame = place.frame;
    let truth = expert.view.labels.get(frame).copied().flatten()?;
    let Some(label) = judged.reading.label_at(frame) else {
        return Some(Kind::Unread);
    };
    let credited = expert.view.credit_in(judged.reading, frame).map(credited_kind);
    if let Some(kind) = credited.filter(|kind| kind.category() <= Category::Rewritten) {
        return Some(kind);
    }
    let key = key_verdict(expert.view, judged.reading, frame, refinements.related_keys);
    let layered = if key == KeyVerdict::Respelled && label.figure() == truth.figure() {
        Kind::KeyRespelled
    } else {
        let spans = [judged.reading.span_at(frame), expert.runs.span_at(frame)];
        combine(key, chord_verdict(&truth, &label, place, spans), refinements.joint_unexplained)
    };
    Some(credited.filter(|kind| kind.category() <= layered.category()).unwrap_or(layered))
}

/// Joins the verdicts on the key and on the chord of a label that no relation on the whole label makes right or
/// written differently. Each layer that differs is judged by its relation; a label that differs in both is
/// unexplained under `joint_unexplained`, since it takes two answers, one for each, to reach it.
pub fn combine(key: KeyVerdict, chord: ChordVerdict, joint_unexplained: bool) -> Kind {
    match (key, chord) {
        (KeyVerdict::Unexplained, ChordVerdict::Unexplained) => Kind::UnexplainedKeyAndChord,
        (KeyVerdict::Unexplained, _) => Kind::UnexplainedKey,
        (_, ChordVerdict::Unexplained) => Kind::UnexplainedChord,
        (KeyVerdict::Same | KeyVerdict::Respelled, ChordVerdict::Same) => Kind::SameChord,
        (KeyVerdict::Same | KeyVerdict::Respelled, ChordVerdict::Respelled) => Kind::UnexplainedChord,
        (key, ChordVerdict::Same) => key.kind(),
        (KeyVerdict::Same | KeyVerdict::Respelled, chord) => chord.kind(),
        _ if joint_unexplained => Kind::KeyAndChordApart,
        _ => Kind::KeyAndChord,
    }
}
