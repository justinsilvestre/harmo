//! Gathers the alternatives of a cadence of the reading ranked first at the end: the cadences its own key reading may
//! be heard to make instead, and the cadence readings that the other hypotheses held imply for its arrival.

use crate::engine::model::KeyHypothesisId;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::output::cadences::alternatives::{
    CadenceReading, Ranked, Ranking, rank_alternatives, with_readings_within,
};
use crate::readers::cadence::hearing::hearing_at;
use crate::readers::cadence::judgment::Judgment;
use crate::readers::cadence::trace::{trace, trace_alternative};
use crate::score::slicing::Slice;

/// Ranks the alternatives of a cadence of the reading ranked first at the end. Those of its own key reading come
/// first, at its own score gap, since the same hypothesis holds them; those of the other hypotheses held follow, in
/// the order they were stored.
pub fn rank_cadence(
    analysis: &Analysis,
    slices: &[Slice],
    config: &OfferConfig,
    judgment: &Judgment,
) -> Ranking {
    let cadence = judgment.cadence();
    let implied = readings_in_beam(analysis, slices, config, cadence.slice);
    let beam = rank_alternatives(&implied, Some(CadenceReading::of(&cadence)));
    let gap = beam.own_gap.unwrap_or(f32::NAN);
    let within = judgment.alternatives.iter().map(|alternative| {
        let arrival = alternative.cadence();
        Ranked {
            time: Some(slices[arrival.slice].start),
            within_reading: true,
            ..Ranked::implied(Some(CadenceReading::of(&arrival)), gap, trace_alternative(alternative, slices))
        }
    });
    with_readings_within(beam, within.collect())
}

/// Returns the cadence reading that each hypothesis held `lag` quarter notes after slice `at` implies for that slice,
/// with its trace. For no cadence, the trace is what the rule that rejected one found. No score sets one reading
/// below another: each has a score gap of nothing.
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
    let gap = 0.0;
    let reading = |&hypothesis: &KeyHypothesisId| match hearing_at(&heard, hypothesis, config.offer_lag) {
        Ok(judgment) => Ranked::implied(
            Some(CadenceReading::of(&judgment.cadence())),
            gap,
            trace(&judgment, heard.slices()),
        ),
        Err(why) => Ranked::implied(None, gap, vec![why]),
    };
    pool.hypotheses.iter().map(reading).collect()
}
