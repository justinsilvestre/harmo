//! Gathers the alternatives of a cadence of the reading ranked first at the end: the cadences its own key reading may
//! be heard to make instead, and the cadence readings that the other hypotheses held imply for its arrival.

use crate::engine::model::KeyHypothesisId;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::output::cadences::alternatives::{CadenceReading, Ranked, rank_alternatives};
use crate::readers::cadence::hearing::hearing_at;
use crate::readers::cadence::judgment::Judgment;
use crate::readers::cadence::trace::{trace, trace_alternative};
use crate::score::slicing::Slice;

/// Returns the alternatives of a cadence of the reading ranked first at the end. Those of its own key reading come
/// first, since the same hypothesis holds them; those of the other hypotheses held follow, in the order they were
/// stored.
pub fn rank_cadence(
    analysis: &Analysis,
    slices: &[Slice],
    config: &OfferConfig,
    judgment: &Judgment,
) -> Vec<Ranked> {
    let cadence = judgment.cadence();
    let implied = readings_in_beam(analysis, slices, config, cadence.slice);
    let others = rank_alternatives(&implied, Some(CadenceReading::of(&cadence)));
    let within = judgment.alternatives.iter().map(|alternative| {
        let arrival = alternative.cadence();
        Ranked {
            time: Some(slices[arrival.slice].start),
            within_reading: true,
            ..Ranked::implied(Some(CadenceReading::of(&arrival)), trace_alternative(alternative, slices))
        }
    });
    within.chain(others).collect()
}

/// Returns the cadence reading that each hypothesis held `lag` quarter notes after slice `at` implies for that slice,
/// with its trace. For no cadence, the trace is what the rule that rejected one found.
pub fn readings_in_beam(
    analysis: &Analysis,
    slices: &[Slice],
    config: &OfferConfig,
    at: usize,
) -> Vec<Ranked> {
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    let Some(pool) = OfferPool::heard(&heard) else {
        return vec![];
    };
    let reading = |&hypothesis: &KeyHypothesisId| match hearing_at(&heard, hypothesis, config.offer_lag) {
        Ok(judgment) => {
            Ranked::implied(Some(CadenceReading::of(&judgment.cadence())), trace(&judgment, heard.slices()))
        }
        Err(why) => Ranked::implied(None, vec![why]),
    };
    pool.hypotheses.iter().map(reading).collect()
}
