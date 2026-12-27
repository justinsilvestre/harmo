//! What `explain` reads at the moment it is asked about: the readings offered for the slice that holds the
//! moment. Why a reading is not offered there is for the trace to say
//! (`explain::trace`).

use crate::analyze::ScoreSearch;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::output::analysis::ReadingOutput;
use harmo::output::offers::{JointOfferOutput, OfferContext, OffersOutput, offers_output};
use harmo::score::model::Score;
use serde::Serialize;

/// A reading offered, with its rank among the readings offered, from 1.
#[derive(Serialize)]
pub struct RankedReading {
    pub reading: ReadingOutput,
    pub rank: usize,
}

/// The readings offered at the moment's slice.
#[derive(Serialize)]
pub struct MomentOutput {
    pub slice: usize,
    pub time: f64,
    pub offered: OffersOutput,
}

/// What reading the moment's readings are read from.
pub struct Moment<'a> {
    pub search: &'a ScoreSearch,
    pub score: &'a Score,
    /// The slice that holds the moment.
    pub at: usize,
}

impl Moment<'_> {
    /// Returns the readings offered for the moment's slice.
    pub fn output(&self) -> MomentOutput {
        let heard = self.heard();
        let offered = offers_output(&self.offer_context(&heard));
        MomentOutput { slice: self.at, time: self.search.slices[self.at].start, offered }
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
}
