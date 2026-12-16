//! The readings offered at each frame as the bench judges them: as the beam stood `EvalConfig::settled_lag`
//! quarter notes later, each with its practical verdict.

use super::piece::context::PieceContext;
use crate::practical::tally::{OfferedVerdict, PieceExperts};
use crate::runner::{EvalConfig, offered_frames};
use harmo::theory::label::Label;

/// The readings offered at one frame that the main expert labels, best first, each with its verdict.
pub type OfferedFrame<'a> = (&'a [Label], &'a [OfferedVerdict]);

pub struct SettledOffers {
    /// The readings offered at each frame, best first.
    pub offered: Vec<Vec<Label>>,
    /// The verdict on each reading offered, at each frame that the main expert labels; empty elsewhere.
    pub verdicts: Vec<Vec<OfferedVerdict>>,
    /// Whether the main expert labels each frame.
    pub labelled: Vec<bool>,
}

impl SettledOffers {
    pub fn new(context: &PieceContext, config: &EvalConfig) -> SettledOffers {
        let settled = config.settled();
        let offered = offered_frames(&context.analysis, context.piece, context.top.len(), &settled);
        let experts = PieceExperts::new(context.piece, config);
        let offers = crate::slice_offers::offers_by_frame(
            &context.analysis,
            &context.piece.slices,
            offered.len(),
            &settled,
        );
        let verdicts = experts.offered_verdicts(&offers);
        let labelled = (0..offered.len()).map(|frame| experts.is_labelled(frame)).collect();
        SettledOffers { offered, verdicts, labelled }
    }

    /// Returns each frame that the main expert labels, with its readings offered and their verdicts.
    pub fn labelled_frames(&self) -> impl Iterator<Item = (usize, OfferedFrame<'_>)> {
        let at = |frame: usize| (frame, (self.offered[frame].as_slice(), self.verdicts[frame].as_slice()));
        (0..self.offered.len()).filter(|frame| self.labelled[*frame]).map(at)
    }
}
