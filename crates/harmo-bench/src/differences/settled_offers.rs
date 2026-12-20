//! The readings offered at each frame as the bench judges them: as the beam stood `EvalConfig::settled_lag`
//! quarter notes later, each with its practical verdict.

use super::piece::context::PieceContext;
use crate::offered::contexts::Offer;
use crate::offered::readings::reading_options;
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
    /// The readings offered at each frame, where the options of an unsettled reading count once
    /// (`offered::readings`): each reading's option whose verdict it takes, with that verdict.
    readings: Vec<(Vec<Label>, Vec<OfferedVerdict>)>,
}

impl SettledOffers {
    pub fn new(context: &PieceContext, config: &EvalConfig) -> SettledOffers {
        let settled = config.settled();
        let offered = offered_frames(&context.analysis, context.piece, context.top.len(), &settled);
        let experts = PieceExperts::new(context.piece, config);
        let (offers, places) = crate::slice_offers::offers_and_places_by_frame(
            &context.analysis,
            &context.piece.slices,
            offered.len(),
            &settled,
        );
        let verdicts = experts.offered_verdicts(&offers);
        let labelled = (0..offered.len()).map(|frame| experts.is_labelled(frame)).collect();
        let reading = |((offers, verdicts), places): ((&Vec<Offer>, &Vec<OfferedVerdict>), &Vec<usize>)| {
            let options = reading_options(verdicts, places);
            (
                options.iter().map(|&o| offers[o].label).collect(),
                options.iter().map(|&o| verdicts[o]).collect(),
            )
        };
        let readings = offers.iter().zip(&verdicts).zip(&places).map(reading).collect();
        SettledOffers { offered, verdicts, labelled, readings }
    }

    /// Returns each frame that the main expert labels, with its readings offered and their verdicts, the options of
    /// an unsettled reading counting once, as the bench counts them.
    pub fn labelled_frames(&self) -> impl Iterator<Item = (usize, OfferedFrame<'_>)> {
        let at = |frame: usize| {
            let (labels, verdicts) = &self.readings[frame];
            (frame, (labels.as_slice(), verdicts.as_slice()))
        };
        (0..self.offered.len()).filter(|frame| self.labelled[*frame]).map(at)
    }
}
