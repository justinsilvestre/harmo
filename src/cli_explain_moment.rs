//! What `explain` reads at the moment it is asked about: the readings offered for the slice that holds the
//! moment, how the hearing of that slice changed later, and, for a reading that is not offered there, why not:
//! how far below the reading ranked first the search held it, or where the search dropped it.

use crate::bench::offer_filter::{Candidate, Unheard, left_out_for};
use crate::bench::offer_pool::OfferPool;
use crate::bench::runner::{EvalConfig, offered_holders};
use crate::cli_analyze::ScoreSearch;
use crate::cli_explain_merge::MergeOutput;
use crate::cli_explain_unheld::NeverHeldOutput;
use crate::engine::history::{ReadingHistory, rank_histories, segment_at};
use crate::engine::model::KeyHypothesisId;
use crate::engine::path::SegmentReading;
use crate::engine::search::KeptReading;
use crate::heard::Heard;
use crate::output::analysis::{ReadingOutput, reading_output};
use crate::output::offers::{JointOfferOutput, OfferContext, OffersOutput, joint_offer, offers_output};
use crate::output::rank_history::HistoryContext;
use crate::output::revision::{RevisionContext, RevisionOutput, RevisionRule, revisions_output, rule_shares};
use crate::score::model::Score;
use crate::score::slicing::measure_at;
use crate::theory::label::Label;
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
    /// For a held reading, why it is left out: `margin`, `count` or `filter`.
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
    /// `beam_margin`, `beam_width` or `chord_hypothesis_width`; or `beyond_margin` where it fell beyond the
    /// beam's margin for good, and only interpretations kept as the best of their key held it from there.
    pub cause: &'static str,
    /// How far its best hypothesis fell below the best one competing for the beam where it was pruned.
    pub score_gap: f32,
    /// For a reading that fell beyond the margin, where the last interpretation holding it was pruned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pruned: Option<PlaceOutput>,
}

/// A place in the score, in quarter notes, with its measure.
#[derive(Serialize)]
pub struct PlaceOutput {
    pub time: f64,
    pub measure: String,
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
        let config = EvalConfig { offer_lag: lag, ..search.config.clone() };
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
        let offered = offered_holders(&heard, &pool, config);
        let left_out_by = if gap > config.offer_margin {
            "margin"
        } else if offered.len() >= config.offer_count {
            "count"
        } else {
            "filter"
        };
        let unheard = heard.reading_at(holder, self.at).and_then(|label| {
            let candidate = Candidate { hypothesis: holder, label: &label, at: self.at };
            left_out_for(&heard, config.offer_filter, &candidate, &offered)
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
        let change = histories
            .iter()
            .filter(is_wanted)
            .find_map(|h| h.changes.last().filter(|c| c.rank.is_none() && c.left_beam.is_some()))?;
        let departure = change.left_beam.as_ref()?;
        // Held by its label, bass included, as `--path` and the held case match it: a reading alone leaves
        // out the bass, and would count an interpretation hearing I6/4 as holding I.
        let holds = |n: KeyHypothesisId| segment_at(analysis, n, self.at).is_some_and(|s| wanted(&s.label()));
        let place = |slice: usize| {
            let time = self.search.slices[slice].start;
            PlaceOutput { time, measure: self.measure_name(time) }
        };
        let (dropped_at, dropped) = match self.fell_beyond_margin(change.slice, &holds) {
            Some((slice, score_gap)) => {
                let PlaceOutput { time, measure } = place(slice);
                let pruned = Some(place(change.slice));
                (slice, DroppedOutput { time, measure, cause: "beyond_margin", score_gap, pruned })
            }
            None => {
                let PlaceOutput { time, measure } = place(change.slice);
                let (cause, score_gap) = (departure.cause, departure.score_gap);
                (change.slice, DroppedOutput { time, measure, cause, score_gap, pruned: None })
            }
        };
        let heard = Heard::through(analysis, &self.search.slices, self.at, dropped_at - 1);
        let beam: Vec<KeyHypothesisId> = heard.latest_beam()?.iter().collect();
        let (beam_holder, _) = best_holder(&heard, &beam, &holds)?;
        let pool = OfferPool::heard(&heard)?;
        let (holder, rank) = best_holder(&heard, &pool.hypotheses, &holds)?;
        let merge = (dropped.pruned.is_none()).then(|| self.merge(change.slice, beam_holder)).flatten();
        Some(UnofferedOutput {
            status: "dropped",
            dropped: Some(dropped),
            merge,
            ..self.compared(&heard, (pool.hypotheses[0], holder), rank)
        })
    }

    /// Returns the slice after which no interpretation within the beam's margin held the reading that `holds`
    /// accepts, up to the slice `pruned` where the last one holding it was pruned, with its best holder's gap
    /// there; or `None` if one within the margin held it until it was pruned. Beyond the margin the beam keeps
    /// only the best interpretation of each key, whatever its score, so a reading held only by such a one
    /// has already fallen out of reach.
    fn fell_beyond_margin(
        &self,
        pruned: usize,
        holds: &dyn Fn(KeyHypothesisId) -> bool,
    ) -> Option<(usize, f32)> {
        let (analysis, slices) = (&self.search.analysis, &self.search.slices);
        let margin = self.search.config.engine.beam_margin;
        let gap_after = |slice: usize| {
            let heard = Heard::through(analysis, slices, self.at, slice);
            let beam: Vec<KeyHypothesisId> = heard.latest_beam()?.iter().collect();
            let (holder, _) = best_holder(&heard, &beam, holds)?;
            Some(heard.score(beam[0]) - heard.score(holder))
        };
        let gaps: Vec<Option<f32>> = (self.at..pruned).map(gap_after).collect();
        let last_within = gaps.iter().rposition(|gap| gap.is_some_and(|g| g <= margin))?;
        let beyond = last_within + 1;
        (beyond < gaps.len()).then(|| (self.at + beyond, gaps[beyond].unwrap_or(f32::INFINITY)))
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
        Heard::at(&self.search.analysis, &self.search.slices, self.at, self.search.config.offer_lag)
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
        OfferContext { heard, history, histories, rules: &search.rules, config: &search.config }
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
