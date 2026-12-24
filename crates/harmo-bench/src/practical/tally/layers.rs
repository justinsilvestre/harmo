//! Judges each reading offered at a frame as a whole label, by its key alone and by its chord alone.

use super::{PieceExperts, better_kind};
use crate::equivalence::detail::JudgedReading;
use crate::offered::contexts::{Offer, judge_in_contexts};
use crate::practical::chord::ChordPlace;
use crate::practical::key::Judged;
use crate::practical::layers::chord_category;
use crate::practical::{Category, ExpertRuns, Kind, ReadingRuns};
use harmo::theory::label::Label;

/// The verdicts on one offered reading at a frame: on the whole label, on its key alone and on its chord alone,
/// each the best against any expert of the piece.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OfferedVerdict {
    pub kind: Kind,
    pub key: Category,
    pub chord: Category,
}

impl PieceExperts<'_> {
    /// Returns the verdicts on each reading offered at each frame, in the order they are offered,
    /// or nothing where the main expert gives no label.
    ///
    /// As in `offered_kinds`, each reading is judged within the reading of the piece it is offered from, the best
    /// verdict on each layer counting, and a label also counts as right or written differently wherever it is
    /// credited on its own. The key and the chord of a label that is right or written differently count as written
    /// differently at least.
    pub fn offered_verdicts(&self, offered: &[Vec<Offer>]) -> Vec<Vec<OfferedVerdict>> {
        self.offered_verdicts_as((0, offered), &|_, _| Judged::Alone)
    }

    /// As `offered_verdicts`, for the readings offered at each frame from `first` on, with the key alone of each judged as
    /// `judged` says, given the frame's place in `offered` and the reading's in the list offered there.
    pub fn offered_verdicts_as(
        &self,
        (first, offered): (usize, &[Vec<Offer>]),
        judged: &dyn Fn(usize, usize) -> Judged,
    ) -> Vec<Vec<OfferedVerdict>> {
        let judge = |reading: &JudgedReading, frame: usize, index: usize| {
            self.verdict_in(reading, frame, judged(frame - first, index))
        };
        let verdicts =
            judge_in_contexts(offered, (first, self.frames()), &judge, (&better_verdict, &is_best));
        verdicts.into_iter().map(|at| at.into_iter().flatten().collect()).collect()
    }

    /// Returns the verdicts on a sequence of labels judged as one reading of the piece, at each frame where the
    /// main expert and the reading give a label, as `offered_verdicts` judges a reading offered.
    pub fn sequence_verdicts(&self, labels: &[Option<Label>]) -> Vec<Option<OfferedVerdict>> {
        let reading = JudgedReading::new(labels);
        let at = |frame: usize| labels[frame].and_then(|_| self.verdict_in(&reading, frame, Judged::Alone));
        (0..labels.len()).map(at).collect()
    }

    /// Returns the verdict on the reading's label at the frame, its key alone judged as `judged` says, or `None`
    /// where the main expert gives no label.
    fn verdict_in(&self, reading: &JudgedReading, frame: usize, judged: Judged) -> Option<OfferedVerdict> {
        let label = reading.label_at(frame)?;
        let in_reading = ReadingRuns { reading };
        let kinds = self.kinds_at(&in_reading, frame)?;
        let key = self.key_category_at(reading, frame, judged)?;
        let chord = self.chord_category_at(&in_reading, frame)?;
        let kind = self.better(kinds.any, &label, frame);
        let floor = credited_floor(kind);
        Some(OfferedVerdict { kind, key: key.min(floor), chord: chord.min(floor) })
    }

    /// Returns the category of the chord alone of the reading at each frame, the best against any expert,
    /// or `None` where the main expert gives no label.
    pub fn chord_categories_of(&self, labels: &[Option<Label>]) -> Vec<Option<Category>> {
        let reading = JudgedReading::new(labels);
        let judged = ReadingRuns { reading: &reading };
        (0..labels.len()).map(|frame| self.chord_category_at(&judged, frame)).collect()
    }

    /// Returns the category of the chord alone of the reading at the frame, the best against any expert, or `None`
    /// where the main expert gives no label.
    pub fn chord_category_at(&self, judged: &ReadingRuns, frame: usize) -> Option<Category> {
        let fit_at_frame = self.refinements.fit_at_frame;
        let place =
            ChordPlace { sounds: &self.piece.sounds, frame, fit_at_frame, thin: self.piece.thin[frame] };
        let against = |index: usize| {
            let expert = ExpertRuns { view: &self.views[index], runs: &self.runs[index] };
            chord_category(&expert, judged, &place)
        };
        let main = against(0)?;
        (1..self.views.len()).filter_map(against).chain([main]).min()
    }
}

/// Returns the better of two verdicts on a reading, on the whole label and on each layer.
pub fn better_verdict(a: OfferedVerdict, b: OfferedVerdict) -> OfferedVerdict {
    OfferedVerdict { kind: better_kind(a.kind, b.kind), key: a.key.min(b.key), chord: a.chord.min(b.chord) }
}

/// Reports whether no other verdict betters this one.
fn is_best(verdict: &OfferedVerdict) -> bool {
    *verdict == OfferedVerdict { kind: Kind::Exact, key: Category::Right, chord: Category::Right }
}

/// Returns the best category that a layer of a label of the given kind can fall below:
/// a label that is right or written differently as a whole is so in each layer at least.
fn credited_floor(kind: Kind) -> Category {
    match kind.category() {
        Category::Right | Category::Rewritten => Category::Rewritten,
        _ => Category::Unexplained,
    }
}
