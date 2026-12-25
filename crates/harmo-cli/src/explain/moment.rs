//! What `explain` reads at the moment it is asked about: the readings offered for the slice that holds the
//! moment, and how the hearing of that slice changed later. Why a reading is not offered there is for the trace to say
//! (`explain::trace`).

use crate::analyze::ScoreSearch;
use harmo::engine::path::SegmentReading;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::output::analysis::ReadingOutput;
use harmo::output::offers::{JointOfferOutput, OfferContext, OffersOutput, offers_output};
use harmo::output::revision::{RevisionContext, RevisionOutput, revisions_output};
use harmo::score::model::Score;
use serde::Serialize;

/// A reading offered, with its rank among the readings offered, from 1.
#[derive(Serialize)]
pub struct RankedReading {
    pub reading: ReadingOutput,
    pub rank: usize,
}

/// The readings offered at the moment's slice and how the hearing of that slice changed afterwards.
#[derive(Serialize)]
pub struct MomentOutput {
    pub slice: usize,
    pub time: f64,
    pub offered: OffersOutput,
    pub revisions: Vec<RevisionOutput>,
}

/// What reading the moment's readings are read from.
pub struct Moment<'a> {
    pub search: &'a ScoreSearch,
    pub score: &'a Score,
    /// The slice that holds the moment.
    pub at: usize,
}

impl Moment<'_> {
    /// Returns the readings offered for the moment's slice, and how the hearing of the slice came round to
    /// the reading of `segment`, the span ranked first at the end that holds it.
    pub fn output(&self, segment: &SegmentReading) -> MomentOutput {
        let heard = self.heard();
        let offered = offers_output(&self.offer_context(&heard));
        let from_moment = SegmentReading {
            slices: (self.at, segment.slices.1),
            start: self.search.slices[self.at].start,
            ..segment.clone()
        };
        let revisions = revisions_output(&self.revision_context(), &from_moment, offered.beam_slice);
        MomentOutput { slice: self.at, time: from_moment.start, offered, revisions }
    }

    /// The readings offered from the states held `lag` quarter notes after the moment, each with its rank.
    pub fn offered_after(&self, lag: f64) -> Vec<RankedReading> {
        let search = self.search;
        let heard = Heard::at(&search.analysis, &search.slices, self.at, lag);
        let config = OfferConfig { offer_lag: lag, ..search.config.offers.clone() };
        let context = OfferContext { config: &config, ..self.offer_context(&heard) };
        let ranked = |offer: JointOfferOutput| RankedReading { reading: offer.reading, rank: offer.rank };
        offers_output(&context).joint.into_iter().map(ranked).collect()
    }

    /// How many quarter notes after the moment begins the readings read from the states held `lag` after it can be given.
    pub fn given_after(&self, lag: f64) -> f64 {
        let slices = &self.search.slices;
        Heard::at(&self.search.analysis, slices, self.at, lag).given_at() - slices[self.at].start
    }

    fn heard(&self) -> Heard<'_> {
        Heard::at(&self.search.analysis, &self.search.slices, self.at, self.search.config.offers.offer_lag)
    }

    fn offer_context<'b>(&'b self, heard: &'b Heard<'b>) -> OfferContext<'b> {
        let search = self.search;
        OfferContext { heard, score: self.score, rules: &search.rules, config: &search.config.offers }
    }

    fn revision_context(&self) -> RevisionContext<'_> {
        let search = self.search;
        RevisionContext {
            score: self.score,
            slices: &search.slices,
            analysis: &search.analysis,
            rules: &search.rules,
        }
    }
}
