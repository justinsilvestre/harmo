//! What each step of the search decided at a slice of everything proposed there, kept where `Config::record_decisions` is
//! set. Every entry is the value that the step returned (`engine::decision`), so nothing here is tested again. With the
//! interpretations stored, whose own reasons `Layers::let_in` gives, it tells what became of every reading of every moment
//! of a piece in one search (`considered`).

use crate::engine::chord::rules::Proposers;
use crate::engine::decision::Reason;
use crate::engine::model::{KeyHypothesisId, Reading};
use crate::engine::parents::opens::{KeptOut, Opens, OpensAfter};
use crate::engine::search::evidence::Contradicted;
use crate::engine::search::listener::keys::OutOfPlay;
use crate::engine::search::listener::merge::opening_merged;
use crate::engine::search::listener::opening::OutOfOpening;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::engine::search::proposals::{Opening, Proposals};
use crate::pitch::Tpc;
use crate::theory::chord::Chord;
use crate::theory::label::Label;

/// What was decided at one slice.
#[derive(Clone, Debug, Default)]
pub struct SliceDecisions {
    /// The chords that the notes suggest, each with the rules that proposed it.
    pub suggested: Vec<(Chord, Proposers)>,
    /// The readings of those chords in a key that no interpretation held lets the music enter.
    pub unentered: Vec<Reading>,
    pub openings: Vec<OpeningDecided>,
    /// The interpretations proposed that were dropped at the slice.
    pub dropped: Vec<Dropped>,
}

/// What was decided of a new reading after the interpretations held.
#[derive(Clone, Debug)]
pub struct OpeningDecided {
    pub reading: Reading,
    /// The bass of its chord at the slice.
    pub bass: Tpc,
    /// After how many interpretations it opens.
    pub opens: usize,
    /// Why it opens after the first of them.
    pub first: Option<Opens>,
    /// Why it does not open after the others, each reason with how many.
    pub kept_out: Vec<(KeptOut, usize)>,
}

impl OpeningDecided {
    /// The reading, with its chord over its bass at the slice.
    pub fn label(&self) -> Label {
        let function = self.reading.function;
        Label::new(function.key, function.tonicized, self.reading.chord, self.bass)
    }
}

/// An interpretation proposed at a slice and dropped there.
#[derive(Clone, Debug)]
pub struct Dropped {
    /// The interpretation it grew from at the slice before, or `NONE`.
    pub parent: KeyHypothesisId,
    /// The others merged into it where its chord begins at the slice.
    pub merged: Box<[KeyHypothesisId]>,
    /// The reading of its last chord, and the slice where that began.
    pub reading: Label,
    pub start: usize,
    pub why: DropReason,
}

/// Why an interpretation was dropped, by the step that dropped it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropReason {
    Chord(Contradicted),
    Opening(OutOfOpening),
    Key(OutOfPlay),
}

impl Reason for DropReason {
    fn rule(&self) -> &'static str {
        match self {
            DropReason::Chord(why) => why.rule(),
            DropReason::Opening(why) => why.rule(),
            DropReason::Key(why) => why.rule(),
        }
    }
}

impl From<Contradicted> for DropReason {
    fn from(why: Contradicted) -> DropReason {
        DropReason::Chord(why)
    }
}

impl From<OutOfOpening> for DropReason {
    fn from(why: OutOfOpening) -> DropReason {
        DropReason::Opening(why)
    }
}

impl From<OutOfPlay> for DropReason {
    fn from(why: OutOfPlay) -> DropReason {
        DropReason::Key(why)
    }
}

impl SliceDecisions {
    /// Returns the record of a slice with what the notes suggest there and which readings no key held lets in.
    pub fn of(proposals: &Proposals) -> SliceDecisions {
        SliceDecisions {
            suggested: proposals.chords.iter().map(|proposed| (proposed.chord, proposed.by)).collect(),
            unentered: proposals.unentered.clone(),
            ..SliceDecisions::default()
        }
    }

    pub fn record_opening(&mut self, opening: &Opening, decided: &OpensAfter) {
        let mut kept_out: Vec<(KeptOut, usize)> = Vec::new();
        for (_, why) in &decided.left_out {
            match kept_out.iter_mut().find(|(other, _)| other == why) {
                Some((_, count)) => *count += 1,
                None => kept_out.push((*why, 1)),
            }
        }
        let first = decided.kept.iter().next().map(|(_, why)| *why);
        let Opening { reading, bass, .. } = *opening;
        self.openings.push(OpeningDecided { reading, bass, opens: decided.kept.len(), first, kept_out });
    }

    /// Records the interpretations that a step dropped, each with the reason it gave.
    pub fn record_dropped<'a, D: Copy + Into<DropReason> + 'a>(
        &mut self,
        pending: &Pending,
        left_out: impl Iterator<Item = (&'a PendingKeyHypothesis, D)>,
    ) {
        self.dropped.extend(left_out.map(|(hypothesis, why)| {
            let segment = pending.segment(hypothesis);
            Dropped {
                parent: hypothesis.parent,
                merged: opening_merged(pending, hypothesis).into(),
                reading: segment.label(),
                start: segment.heard.start as usize,
                why: why.into(),
            }
        }));
    }
}
