//! What each step of the search decided at a slice of everything proposed there, kept where `Config::record_decisions` is
//! set. Every entry is the value that the step returned (`engine::decision`), so nothing here is tested again. With the
//! interpretations stored, whose own reasons `Layers::let_in` gives, it tells what became of every reading of every moment
//! of a piece in one search (`considered`).

use crate::engine::chord::rules::Proposers;
use crate::engine::decision::Reason;
use crate::engine::key::hooks::NotAdmitted;
use crate::engine::model::{KeyHypothesisId, Reading};
use crate::engine::parents::opens::{KeptOut, Opens, OpensAfter};
use crate::engine::search::again::HeardAgain;
use crate::engine::search::exits::Exits;
use crate::engine::search::listener::keys::OutOfPlay;
use crate::engine::search::listener::opening::OutOfOpening;
use crate::engine::search::proposals::{Opening, Proposals};
use crate::engine::search::slice::Observer;
use crate::pitch::Tpc;
use crate::rules::chord::condition::RuledBy;
use crate::rules::chord::condition::unresolved::NoKind;
use crate::rules::grounds::HeardNote;
use crate::theory::chord::Chord;
use crate::theory::label::Label;

/// What was decided at one slice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SliceDecisions {
    /// The chords that the notes suggest, each with the rules that proposed it.
    pub suggested: Vec<(Chord, Proposers)>,
    /// The readings of those chords in a key that no interpretation held lets the music enter.
    pub unentered: Vec<(Reading, NotAdmitted)>,
    pub openings: Vec<OpeningDecided>,
    /// The interpretations proposed that were dropped at the slice.
    pub dropped: Vec<Dropped>,
}

/// What was decided of a new reading after the interpretations held.
#[derive(Clone, Debug, PartialEq)]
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
#[derive(Clone, Debug, PartialEq)]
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

impl Dropped {
    /// The interpretations that it grew from: its parent, then those merged into it.
    pub fn before(&self) -> impl Iterator<Item = KeyHypothesisId> + '_ {
        std::iter::once(self.parent).chain(self.merged.iter().copied())
    }
}

/// Why an interpretation was dropped, by the step that dropped it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropReason {
    Chord(RuledBy),
    Opening(OutOfOpening),
    Key(OutOfPlay),
}

impl DropReason {
    /// The rule that dropped the interpretation, with the note outside the chord or the key that it names, if it names one, and
    /// why that note fits no kind. Reasons alike in this are counted as one, though they may differ in what else they name.
    pub fn told_by(&self) -> (&'static str, Option<HeardNote>, Option<NoKind>) {
        let (note, kind) = match self {
            DropReason::Chord(why) => why.note().map(|note| (note.line.note, note.why)).unzip(),
            DropReason::Opening(OutOfOpening::OutsideScale(note, _)) => (Some(*note), None),
            DropReason::Opening(OutOfOpening::SettledElsewhere(..)) | DropReason::Key(_) => (None, None),
        };
        (self.rule(), note, kind)
    }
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

impl Observer for SliceDecisions {
    fn opening(&mut self, opening: &Opening, decided: OpensAfter) {
        self.openings.push(OpeningDecided::of(opening, &decided));
    }

    fn proposed(&mut self, proposals: Proposals, _: Exits) {
        self.suggested = suggested(&proposals);
        self.unentered = proposals.unentered;
    }
}

impl SliceDecisions {
    /// Returns what a slice heard again decided, as the search records it.
    pub fn again(again: &HeardAgain) -> SliceDecisions {
        let openings = again.proposals.openings.iter().zip(&again.opens);
        SliceDecisions {
            suggested: suggested(&again.proposals),
            unentered: again.proposals.unentered.clone(),
            openings: openings.map(|(opening, decided)| OpeningDecided::of(opening, decided)).collect(),
            dropped: again.heard.dropped(),
        }
    }
}

fn suggested(proposals: &Proposals) -> Vec<(Chord, Proposers)> {
    proposals.chords.iter().map(|proposed| (proposed.chord, proposed.by)).collect()
}

impl OpeningDecided {
    fn of(opening: &Opening, decided: &OpensAfter) -> OpeningDecided {
        let mut kept_out: Vec<(KeptOut, usize)> = Vec::new();
        for (_, why) in &decided.left_out {
            match kept_out.iter_mut().find(|(other, _)| other == why) {
                Some((_, count)) => *count += 1,
                None => kept_out.push((*why, 1)),
            }
        }
        let first = decided.kept.iter().next().map(|(_, why)| *why);
        let Opening { reading, bass, .. } = *opening;
        OpeningDecided { reading, bass, opens: decided.kept.len(), first, kept_out }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::search::listener::keys::NotInPlay;
    use crate::memory::key::play::Locals;
    use crate::theory::key::{Key, Mode};

    #[test]
    fn a_key_out_of_play_beside_different_keys_is_told_as_one_reason() {
        let beside = |tonic| {
            let (held, locals) = (Key::new(tonic, Mode::Major), Locals::none());
            let keys = NotInPlay { held, locals, other_mode: None, ended: false, not_common: None };
            DropReason::Key(OutOfPlay::NotInPlay(keys))
        };
        assert_ne!(beside(0), beside(1));
        assert_eq!(beside(0).told_by(), beside(1).told_by());
    }
}
