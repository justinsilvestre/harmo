//! What `explain` reads at the moment it is asked about: the readings offered for the slice that holds the
//! moment, how the hearing of that slice changed later, and, for a reading that is not offered there, why not:
//! why a reading held is left out, or what the search did with a reading no interpretation holds.

use crate::analyze::ScoreSearch;
use crate::explain::unheld::NeverHeldOutput;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::path::SegmentReading;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::evidence::notes::{chord_has_evidence, states_no_chord};
use harmo::offers::offer::filter::{Candidate, Unheard, left_out_for};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offer::pool::chord_bass::Basses;
use harmo::offers::offered::holders::{offered_holders, too_costly};
use harmo::output::analysis::ReadingOutput;
use harmo::output::offers::{JointOfferOutput, OfferContext, OffersOutput, offers_output};
use harmo::output::revision::{RevisionContext, RevisionOutput, revisions_output};
use harmo::score::model::Score;
use harmo::score::slicing::measure_at;
use harmo::theory::label::Label;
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

/// Why a reading is not among those offered at the moment.
#[derive(Serialize)]
pub struct UnofferedOutput {
    /// `held` when the search holds it when the readings are offered, `never_held` when no hypothesis does.
    pub status: &'static str,
    /// For a held reading, why it is left out: `evidence` (the notes do not support its chord), `figure` (its bass is
    /// only a note of a broken chord), `count`, `filter`, or `cost` (it costs too much to believe beside the cheapest).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_out_by: Option<&'static str>,
    /// For a reading left out by its cost, the reason in one sentence (`offers::order::cost`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// For a reading the filter leaves out, the member of its chord not yet heard: `root` or `seventh`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unheard: Option<&'static str>,
    /// For a reading no interpretation holds when the readings are offered, what the search did with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub never_held: Option<NeverHeldOutput>,
}

impl UnofferedOutput {
    /// An output with nothing found but its status.
    pub fn status(status: &'static str) -> UnofferedOutput {
        UnofferedOutput { status, left_out_by: None, reason: None, unheard: None, never_held: None }
    }
}

/// Reports whether the bass of a reading is only a note of a broken chord (`Basses::figure_note`).
fn is_over_figure_note(heard: &Heard, holder: KeyHypothesisId, label: Label) -> bool {
    let Some(segment) = heard.segment_at(holder, heard.now()) else { return false };
    let basses = Basses::of(
        &heard.slices()[..=heard.last()],
        heard.now(),
        label.chord(),
        segment.heard.start as usize,
    );
    basses.figure_note(label.bass()).is_some()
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

    /// Describes why the reading that `wanted` accepts is not offered at the moment.
    pub fn unoffered(&self, wanted: &dyn Fn(&Label) -> bool) -> UnofferedOutput {
        self.too_costly(wanted).or_else(|| self.held(wanted)).unwrap_or_else(|| self.never_held(wanted))
    }

    /// Why the reading costs too much to be offered, where it was among those chosen for the moment.
    fn too_costly(&self, wanted: &dyn Fn(&Label) -> bool) -> Option<UnofferedOutput> {
        let heard = self.heard();
        let config = &self.search.config.offers;
        let pool = OfferPool::for_offers(&heard, config)?;
        let left_out = too_costly(&heard, &pool, config);
        let (_, reason) = left_out.into_iter().find(|(label, _)| wanted(label))?;
        Some(UnofferedOutput {
            left_out_by: Some("cost"),
            reason: Some(reason),
            ..UnofferedOutput::status("held")
        })
    }

    /// Returns the readings offered at the moment as the beam stood `lag` quarter notes after it.
    /// The readings offered `lag` quarter notes after the moment, each with its rank.
    pub fn offered_after(&self, lag: f64) -> Vec<RankedReading> {
        let search = self.search;
        let heard = Heard::at(&search.analysis, &search.slices, self.at, lag);
        let config = OfferConfig { offer_lag: lag, ..search.config.offers.clone() };
        let context = OfferContext { config: &config, ..self.offer_context(&heard) };
        let ranked = |offer: JointOfferOutput| RankedReading { reading: offer.reading, rank: offer.rank };
        offers_output(&context).joint.into_iter().map(ranked).collect()
    }

    pub fn held(&self, wanted: &dyn Fn(&Label) -> bool) -> Option<UnofferedOutput> {
        let heard = self.heard();
        let pool = OfferPool::heard(&heard)?;
        let holds = |n: KeyHypothesisId| heard.reading_at(n, self.at).is_some_and(|label| wanted(&label));
        let holder = pool.hypotheses.iter().copied().find(|&n| holds(n))?;
        let config = &self.search.config;
        let offered = offered_holders(&heard, &pool, &config.offers);
        let by_evidence = !states_no_chord(&heard);
        let has_evidence = |label: Label| chord_has_evidence(&heard, holder, &label);
        let unheard = heard.reading_at(holder, self.at).and_then(|label| {
            let candidate = Candidate { hypothesis: holder, label: &label, at: self.at };
            left_out_for(&heard, config.offers.offer_filter, &candidate, &offered)
        });
        let left_out_by = match heard.reading_at(holder, self.at) {
            Some(label) if by_evidence && !has_evidence(label) => "evidence",
            Some(label) if unheard.is_none() && is_over_figure_note(&heard, holder, label) => "figure",
            _ => "filter",
        };
        Some(UnofferedOutput {
            left_out_by: Some(left_out_by),
            unheard: unheard.map(|member| match member {
                Unheard::Root => "root",
                Unheard::Seventh => "seventh",
            }),
            ..UnofferedOutput::status("held")
        })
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

    pub(crate) fn measure_name(&self, time: f64) -> String {
        let measures = &self.score.measures;
        measures[measure_at(measures, time)].number.clone()
    }
}
