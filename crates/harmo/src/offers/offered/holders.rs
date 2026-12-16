//! The readings offered for a moment: those the beam holds within the offer margin, and those the offer rules add.

use crate::engine::history::segment_at;
use crate::engine::layers::ranking::Ranking;
use crate::engine::model::{Function, KeyHypothesisId};
use crate::engine::search::Analysis;
use crate::heard::{Heard, lagged_slice};
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::states_no_chord;
use crate::offers::evidence::readings_by_evidence;
use crate::offers::offer::OFFER_RULES;
use crate::offers::offer::filter::{Candidate, is_left_out};
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::by_states::unsettled::unsettled_places;
use crate::offers::offered::by_states::{Given, given_by_states, offered_by_states};
use crate::score::slicing::Slice;
use crate::theory::label::Label;

/// Returns the beam as it stood `lag` quarter notes after the slice `at` began, best first.
pub fn lagged_beam(analysis: &Analysis, slices: &[Slice], at: usize, lag: f64) -> Option<Ranking<Function>> {
    analysis.layers.key.ranking(lagged_slice(slices, at, lag))
}

pub fn offered_at(analysis: &Analysis, slices: &[Slice], at: usize, config: &OfferConfig) -> Vec<Label> {
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    OfferPool::for_offers(&heard, config).map_or(vec![], |pool| offered_from(&heard, &pool, config))
}

/// Returns the readings offered at slice `at`, as `offered_at` does, each with the place of the reading it is an
/// option of: in the search that holds a listener state, the options of one unsettled reading share a place
/// (`by_states::unsettled`); otherwise each reading has its own.
pub fn offered_readings_at(
    analysis: &Analysis,
    slices: &[Slice],
    at: usize,
    config: &OfferConfig,
) -> Vec<(Label, usize)> {
    offered_held_at(analysis, slices, at, config)
        .into_iter()
        .map(|(_, label, place)| (label, place))
        .collect()
}

/// A reading offered with the hypothesis it is offered from and the place of the reading it is an option of.
pub type OfferedHeld = (KeyHypothesisId, Label, usize);

/// Returns what `offered_readings_at` returns, each reading with the hypothesis it is offered from.
pub fn offered_held_at(
    analysis: &Analysis,
    slices: &[Slice],
    at: usize,
    config: &OfferConfig,
) -> Vec<OfferedHeld> {
    let given = offered_given_at(analysis, slices, at, config);
    given.into_iter().map(|(givers, label, place)| (givers[0], label, place)).collect()
}

/// A reading offered with every hypothesis it is offered from (`by_states::Given`) and the place of the reading
/// it is an option of.
pub type OfferedGiven = (Vec<KeyHypothesisId>, Label, usize);

/// Returns what `offered_readings_at` returns, each reading with every hypothesis it is offered from: in the search
/// that holds a listener state, each that holds it, or for another answer to an open question, each that holds a
/// reading it answers; otherwise the one it is offered from.
pub fn offered_given_at(
    analysis: &Analysis,
    slices: &[Slice],
    at: usize,
    config: &OfferConfig,
) -> Vec<OfferedGiven> {
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    let Some(pool) = OfferPool::for_offers(&heard, config) else { return vec![] };
    let offered = offered_given(&heard, &pool, config);
    let places = match config.offers_by_states(&heard) {
        true => unsettled_places(&heard, &offered),
        false => (0..offered.len()).collect(),
    };
    offered.into_iter().zip(places).map(|((givers, label, _), place)| (givers, label, place)).collect()
}

/// Returns what `offered_sourced` returns, each reading with every hypothesis it is offered from
/// (`offered_given_at`).
pub fn offered_given(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Given> {
    if config.offers_by_states(heard) {
        let _unscored = crate::engine::unscored::forbid(true);
        return given_by_states(heard, pool, config);
    }
    let offered = offered_sourced(heard, pool, config);
    offered.into_iter().map(|(holder, label, source)| (vec![holder], label, source)).collect()
}

/// Returns the distinct readings of the slice heard now that `pool` offers under the offer count and margin.
pub fn offered_from(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Label> {
    offered_holders(heard, pool, config).into_iter().map(|(_, label)| label).collect()
}

/// Where the offered readings are chosen: by their evidence in the music heard, or where the notes state no chord,
/// within the offer margin, past the offer filter; in either case up to the offer count.
pub const OFFER_CODE: &str = concat!(file!(), ":", line!());

/// The offer rule before which the chords that the notes of the moment support further from the best score are
/// offered: after the readings that the rules before it add beside readings within the margin.
pub const FURTHER_BEFORE: &str = "offer.chord_at_the_time";

/// Returns the readings that `offered_from` gives, in order of score, each with the best hypothesis of `pool` holding
/// it.
///
/// The readings held are offered by their evidence in the music heard (`offers::evidence`), except where the notes
/// near the moment state no chord, as in a single line or two voices: the notes then leave several chords open, and
/// the readings within the offer margin are offered as the scores rank them. The same holds where no reading within
/// the margin has evidence. In the search that holds a listener state, the readings are those the states and pasts
/// give the moment, with no count or margin (`by_states`).
pub fn offered_holders(
    heard: &Heard,
    pool: &OfferPool,
    config: &OfferConfig,
) -> Vec<(KeyHypothesisId, Label)> {
    offered_sourced(heard, pool, config).into_iter().map(|(h, label, _)| (h, label)).collect()
}

/// Returns what `offered_holders` returns, with the step of the offering that added each reading.
pub fn offered_sourced(
    heard: &Heard,
    pool: &OfferPool,
    config: &OfferConfig,
) -> Vec<(KeyHypothesisId, Label, &'static str)> {
    if config.offers_by_states(heard) {
        let _unscored = crate::engine::unscored::forbid(true);
        return offered_by_states(heard, pool, config);
    }
    let mut offered: Vec<(KeyHypothesisId, Label)> = Vec::new();
    let mut sources: Vec<&'static str> = Vec::new();
    // Readings that the offer filter leaves out, which still take up a place in the list.
    let mut held_places: Vec<Label> = Vec::new();
    let (merged_last, held): (Vec<_>, Vec<_>) = pool
        .within(heard, config.offer_margin)
        .partition(|&h| config.merged_offers.is_some() && pool.is_merged(h));
    let by_evidence =
        (!states_no_chord(heard)).then(|| readings_by_evidence(heard, pool, config.offer_margin));
    let (near, further, evidence_sources) = by_evidence
        .map_or((vec![], vec![], vec![]), |readings| (readings.near, readings.further, readings.sources));
    let near_count = near.len();
    offered.extend(near.into_iter().take(config.offer_count));
    sources.extend(evidence_sources.iter().take(offered.len()));
    if offered.is_empty() {
        take_within(heard, config, &held, (&mut offered, &mut held_places), config.offer_count);
        let tag = if states_no_chord(heard) { "margin.no_chord_stated" } else { "margin.no_evidence" };
        sources.resize(offered.len(), tag);
    }
    let mut further = Some(further);
    for (index, rule) in OFFER_RULES.iter().enumerate() {
        if rule.id == FURTHER_BEFORE {
            let further = further.take().unwrap_or_default();
            for (reading, source) in further.into_iter().zip(evidence_sources.iter().skip(near_count)) {
                let before = offered.len();
                add_new(&mut offered, vec![reading], config.offer_count);
                if offered.len() > before {
                    sources.push(source);
                }
            }
        }
        if config.offers_by(index)
            && let Some(added) = (rule.add)(heard, pool, config, &offered)
        {
            offered.push(added);
            sources.push(rule.id);
        }
    }
    if let Some(count) = config.merged_offers {
        let limit = config.offer_count.min(offered.len() + held_places.len() + count);
        take_within(heard, config, &merged_last, (&mut offered, &mut held_places), limit);
        sources.resize(offered.len(), "merged");
    }
    offered.into_iter().zip(sources).map(|((h, label), source)| (h, label, source)).collect()
}

/// Adds to `offered` those of `readings` it lacks, in order, while it holds fewer than `limit`.
fn add_new(
    offered: &mut Vec<(KeyHypothesisId, Label)>,
    readings: Vec<(KeyHypothesisId, Label)>,
    limit: usize,
) {
    for reading in readings {
        if offered.len() < limit && !offered.iter().any(|(_, seen)| *seen == reading.1) {
            offered.push(reading);
        }
    }
}

/// Adds to `offered` the distinct readings of `hypotheses`, in order, past the offer filter, until the list,
/// with the places of readings the filter leaves out, holds `limit`.
fn take_within(
    heard: &Heard,
    config: &OfferConfig,
    hypotheses: &[KeyHypothesisId],
    (offered, held_places): (&mut Vec<(KeyHypothesisId, Label)>, &mut Vec<Label>),
    limit: usize,
) {
    for &hypothesis in hypotheses {
        if offered.len() + held_places.len() >= limit {
            break;
        }
        let Some(label) = heard.reading_at(hypothesis, heard.now()) else {
            continue;
        };
        let candidate = Candidate { hypothesis, label: &label, at: heard.now() };
        let is_new = !offered.iter().any(|(_, seen)| *seen == label) && !held_places.contains(&label);
        if !is_new {
            continue;
        }
        if is_left_out(heard, config.offer_filter, &candidate, offered) {
            held_places.push(label);
        } else {
            offered.push((hypothesis, label));
        }
    }
}

/// Returns the label that the hypothesis `hypothesis` gives the slice `at`.
pub fn reading_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<Label> {
    segment_at(analysis, hypothesis, at).map(|segment| segment.label())
}
