//! Judges each reading offered at a frame as a whole label, by its key alone and by its chord alone.

use super::PieceExperts;
use crate::equivalence::detail::JudgedReading;
use crate::practical::chord::ChordPlace;
use crate::practical::key::Judged;
use crate::practical::layers::chord_category;
use crate::practical::{Category, ExpertRuns, Kind, ReadingRuns};
use harmo::score::frames::LabelRuns;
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
    /// Returns the verdicts on each reading offered at each frame, the first reading first,
    /// or nothing where the main expert gives no label.
    ///
    /// As in `offered_kinds`, the readings of one rank are judged together as a reading of the piece,
    /// and a label also counts as right or written differently wherever it is credited on its own.
    /// The key and the chord of a label that is right or written differently count as written differently at least.
    pub fn offered_verdicts(&self, offered: &[Vec<Label>]) -> Vec<Vec<OfferedVerdict>> {
        self.offered_verdicts_as(offered, &|_, _| Judged::Alone)
    }

    /// As `offered_verdicts`, with the key alone of the reading at each frame and rank judged as `judged` says.
    pub fn offered_verdicts_as(
        &self,
        offered: &[Vec<Label>],
        judged: &dyn Fn(usize, usize) -> Judged,
    ) -> Vec<Vec<OfferedVerdict>> {
        let ranks = offered.iter().map(Vec::len).max().unwrap_or(0);
        let mut verdicts: Vec<Vec<OfferedVerdict>> = vec![Vec::new(); offered.len()];
        for rank in 0..ranks {
            let labels: Vec<Option<Label>> = offered.iter().map(|at| at.get(rank).copied()).collect();
            let kinds = self.kinds_of(&labels);
            let keys = self.key_categories_of(&labels, &|frame| judged(frame, rank));
            let chords = self.chord_categories_of(&labels);
            for (frame, label) in labels.iter().enumerate() {
                let (Some(label), Some(kinds), Some(key), Some(chord)) =
                    (label, kinds[frame], keys[frame], chords[frame])
                else {
                    continue;
                };
                let kind = self.better(kinds.any, label, frame);
                let floor = credited_floor(kind);
                verdicts[frame].push(OfferedVerdict { kind, key: key.min(floor), chord: chord.min(floor) });
            }
        }
        verdicts
    }

    /// Returns the category of the chord alone of the reading at each frame, the best against any expert,
    /// or `None` where the main expert gives no label.
    pub fn chord_categories_of(&self, labels: &[Option<Label>]) -> Vec<Option<Category>> {
        let (reading, runs) = (JudgedReading::new(labels), LabelRuns::new(labels));
        let judged = ReadingRuns { reading: &reading, runs: &runs };
        let fit_at_frame = self.refinements.fit_at_frame;
        let at = |frame: usize| {
            let place =
                ChordPlace { sounds: &self.piece.sounds, frame, fit_at_frame, thin: self.piece.thin[frame] };
            let against = |index: usize| {
                let expert = ExpertRuns { view: &self.views[index], runs: &self.runs[index] };
                chord_category(&expert, &judged, &place)
            };
            let main = against(0)?;
            (1..self.views.len()).filter_map(against).chain([main]).min()
        };
        (0..labels.len()).map(at).collect()
    }
}

/// Returns the best category that a layer of a label of the given kind can fall below:
/// a label that is right or written differently as a whole is so in each layer at least.
fn credited_floor(kind: Kind) -> Category {
    match kind.category() {
        Category::Right | Category::Rewritten => Category::Rewritten,
        _ => Category::Unexplained,
    }
}
