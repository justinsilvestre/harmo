//! What `explain` reads at the moment it is asked about: the readings offered for the slice that holds the
//! moment, how the hearing of that slice changed later, and, for a reading that is not offered there, why not:
//! how far below the reading ranked first the search held it, or where the search dropped it.

use crate::analyze::ScoreSearch;
use crate::explain::merge::MergeOutput;
use crate::explain::unheld::NeverHeldOutput;
use harmo::engine::history::{ReadingHistory, rank_histories, reading_at, segment_at};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::path::SegmentReading;
use harmo::engine::search::KeptReading;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::evidence::notes::{chord_has_evidence, states_no_chord};
use harmo::offers::offer::filter::{Candidate, Unheard, left_out_for};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_holders;
use harmo::output::analysis::{ReadingOutput, reading_output};
use harmo::output::offers::{JointOfferOutput, OfferContext, OffersOutput, joint_offer, offers_output};
use harmo::output::rank_history::HistoryContext;
use harmo::output::revision::{RevisionContext, RevisionOutput, RevisionRule, revisions_output, rule_shares};
use harmo::score::model::Score;
use harmo::score::slicing::measure_at;
use harmo::theory::label::Label;
use serde::Serialize;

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
    /// `held` when the search holds it when the readings are offered, `dropped` when it held it for the
    /// moment and dropped it before then, `never_held` when no hypothesis held it after the moment.
    pub status: &'static str,
    /// For a held reading, why it is left out: `evidence` (the notes do not support its chord), `named` (its chord is
    /// offered in another key, or only once), `margin` (where the notes state no chord), `count` or `filter`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_out_by: Option<&'static str>,
    /// For a reading the filter leaves out, the member of its chord not yet heard: `root` or `seventh`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unheard: Option<&'static str>,
    /// The reading as its best holder heard it, when it was last held, as an offer is described.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offer: Option<JointOfferOutput>,
    /// The reading ranked first in the same beam, which it is compared with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<ReadingOutput>,
    /// Its place among the distinct readings of that beam, the first being 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<usize>,
    /// How far its best holder fell below the best hypothesis of that beam.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<f32>,
    /// Where it was last held, for a dropped reading, and where and why it left the beam.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dropped: Option<DroppedOutput>,
    /// Each rule's share of the gap, positive where it favours the reading ranked first (`to`), with what it
    /// found in each (`to` for the first, `from` for this reading), as a revision gives them.
    pub rules: Vec<RevisionRule>,
    /// Where it was dropped, when a new chord began there after another interpretation than its holder's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge: Option<MergeOutput>,
    /// For a reading no interpretation holds when the readings are offered, what the search did with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub never_held: Option<NeverHeldOutput>,
}

impl UnofferedOutput {
    /// An output with nothing found but its status.
    pub fn status(status: &'static str) -> UnofferedOutput {
        UnofferedOutput {
            status,
            left_out_by: None,
            unheard: None,
            offer: None,
            first: None,
            rank: None,
            gap: None,
            dropped: None,
            rules: vec![],
            merge: None,
            never_held: None,
        }
    }
}

#[derive(Serialize)]
pub struct DroppedOutput {
    /// When it was pruned.
    pub time: f64,
    pub measure: String,
    /// `beam_margin`, `beam_width` or `chord_hypothesis_width`.
    pub cause: &'static str,
    /// How far its best hypothesis fell below the best one competing for the beam where it was pruned.
    pub score_gap: f32,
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
        let (histories, history) = self.histories();
        let heard = self.heard();
        let offered = offers_output(&self.offer_context(&heard, &history, &histories));
        let from_moment = SegmentReading {
            slices: (self.at, segment.slices.1),
            start: self.search.slices[self.at].start,
            ..segment.clone()
        };
        let revisions =
            revisions_output(&self.revision_context(), &from_moment, &histories, offered.beam_slice);
        MomentOutput { slice: self.at, time: from_moment.start, offered, revisions }
    }

    /// Describes why the reading that `wanted` accepts is not offered at the moment; `forced` searches again
    /// keeping the best interpretation that holds a given label.
    pub fn unoffered(
        &self,
        wanted: &dyn Fn(&Label) -> bool,
        forced: &dyn Fn(KeptReading) -> Option<UnofferedOutput>,
    ) -> UnofferedOutput {
        self.held(wanted).or_else(|| self.dropped(wanted)).unwrap_or_else(|| self.never_held(wanted, forced))
    }

    /// Returns the readings offered at the moment as the beam stood `lag` quarter notes after it.
    pub fn offered_after(&self, lag: f64) -> Vec<ReadingOutput> {
        let search = self.search;
        let heard = Heard::at(&search.analysis, &search.slices, self.at, lag);
        let (histories, history) = self.histories();
        let config = OfferConfig { offer_lag: lag, ..search.config.offers.clone() };
        let context = OfferContext { config: &config, ..self.offer_context(&heard, &history, &histories) };
        offers_output(&context).joint.into_iter().map(|offer| offer.reading).collect()
    }

    pub fn held(&self, wanted: &dyn Fn(&Label) -> bool) -> Option<UnofferedOutput> {
        let heard = self.heard();
        let pool = OfferPool::heard(&heard)?;
        let holds = |n: KeyHypothesisId| heard.reading_at(n, self.at).is_some_and(|label| wanted(&label));
        let (holder, rank) = best_holder(&heard, &pool.hypotheses, &holds)?;
        let first = pool.hypotheses[0];
        let config = &self.search.config;
        let gap = pool.best - heard.score(holder);
        let offered = offered_holders(&heard, &pool, &config.offers);
        let by_evidence = !states_no_chord(&heard);
        let near = gap <= config.offers.offer_margin;
        let has_evidence = |label: Label| chord_has_evidence(&heard, holder, &label, near);
        let left_out_by =
            if by_evidence && heard.reading_at(holder, self.at).is_some_and(|l| !has_evidence(l)) {
                "evidence"
            } else if !near {
                if by_evidence { "named" } else { "margin" }
            } else if offered.len() >= config.offers.offer_count {
                "count"
            } else {
                "filter"
            };
        let unheard = heard.reading_at(holder, self.at).and_then(|label| {
            let candidate = Candidate { hypothesis: holder, label: &label, at: self.at };
            left_out_for(&heard, config.offers.offer_filter, &candidate, &offered)
        });
        Some(UnofferedOutput {
            status: "held",
            left_out_by: Some(left_out_by),
            unheard: unheard.map(|member| match member {
                Unheard::Root => "root",
                Unheard::Seventh => "seventh",
            }),
            ..self.compared(&heard, (first, holder), rank)
        })
    }

    fn dropped(&self, wanted: &dyn Fn(&Label) -> bool) -> Option<UnofferedOutput> {
        let analysis = &self.search.analysis;
        let (histories, _) = self.histories();
        let is_wanted = |h: &&ReadingHistory| {
            segment_at(analysis, h.hypothesis, self.at).is_some_and(|s| wanted(&s.label()))
        };
        let (history, change) = histories.iter().filter(is_wanted).find_map(|h| {
            let change = h.changes.last().filter(|c| c.rank.is_none() && c.left_beam.is_some())?;
            Some((h, change))
        })?;
        let departure = change.left_beam.as_ref()?;
        let heard = Heard::through(analysis, &self.search.slices, self.at, change.slice - 1);
        let beam: Vec<KeyHypothesisId> = heard.latest_beam()?.iter().collect();
        let holds = |n: KeyHypothesisId| reading_at(analysis, n, self.at) == Some(history.reading);
        let (holder, rank) = best_holder(&heard, &beam, &holds)?;
        let time = self.search.slices[change.slice].start;
        let dropped = DroppedOutput {
            time,
            measure: self.measure_name(time),
            cause: departure.cause,
            score_gap: departure.score_gap,
        };
        Some(UnofferedOutput {
            status: "dropped",
            dropped: Some(dropped),
            merge: self.merge(change.slice, holder),
            ..self.compared(&heard, (beam[0], holder), rank)
        })
    }

    /// Describes `holder`'s reading against the reading of `first`, the best hypothesis of the beam heard.
    pub(crate) fn compared(
        &self,
        heard: &Heard,
        (first, holder): (KeyHypothesisId, KeyHypothesisId),
        rank: usize,
    ) -> UnofferedOutput {
        let (histories, history) = self.histories();
        let context = self.offer_context(heard, &history, &histories);
        let best = heard.score(first);
        let first_reading = heard
            .segment_covering(first, self.at)
            .map(|s| reading_output(&s.label, s.reading.function.category));
        let (rules, _) = rule_shares(&self.revision_context(), (first, holder));
        UnofferedOutput {
            offer: Some(joint_offer(&context, holder, best)),
            first: first_reading,
            rank: Some(rank),
            gap: Some(best - heard.score(holder)),
            rules,
            ..UnofferedOutput::status("")
        }
    }

    fn heard(&self) -> Heard<'_> {
        Heard::at(&self.search.analysis, &self.search.slices, self.at, self.search.config.offers.offer_lag)
    }

    fn histories(&self) -> (Vec<ReadingHistory>, HistoryContext<'_>) {
        let search = self.search;
        let context = HistoryContext {
            at: self.at,
            score: self.score,
            slices: &search.slices,
            analysis: &search.analysis,
        };
        (rank_histories(&search.analysis, self.at), context)
    }

    fn offer_context<'b>(
        &'b self,
        heard: &'b Heard<'b>,
        history: &'b HistoryContext<'b>,
        histories: &'b [ReadingHistory],
    ) -> OfferContext<'b> {
        let search = self.search;
        OfferContext { heard, history, histories, rules: &search.rules, config: &search.config.offers }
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

/// Returns the first of `hypotheses` (best first) that `holds` accepts, with the place of its reading of the
/// slice heard now among the distinct readings of the list, the first being 1.
pub(crate) fn best_holder(
    heard: &Heard,
    hypotheses: &[KeyHypothesisId],
    holds: &dyn Fn(KeyHypothesisId) -> bool,
) -> Option<(KeyHypothesisId, usize)> {
    let mut seen: Vec<Label> = Vec::new();
    for &hypothesis in hypotheses {
        let Some(label) = heard.reading_at(hypothesis, heard.now()) else { continue };
        if !seen.contains(&label) {
            seen.push(label);
        }
        if holds(hypothesis) {
            return Some((hypothesis, seen.iter().position(|l| *l == label).map_or(seen.len(), |p| p + 1)));
        }
    }
    None
}
