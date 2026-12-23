//! The readings offered for a moment: those the search gives it (`by_states`).

use crate::engine::history::segment_at;
use crate::engine::layers::ranking::Ranking;
use crate::engine::model::{Function, KeyHypothesisId};
use crate::engine::search::Analysis;
use crate::engine::search::listener::trace;
use crate::heard::{Heard, lagged_slice};
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::by_states::unsettled::unsettled_places;
use crate::offers::offered::by_states::{Given, given_by_states, offered_by_states};
use crate::offers::order::cost::{LeftOut, affordable, costs, left_out};
use crate::offers::order::{Moment, ordered};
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

/// Returns the readings that the states held give slice `at`, before the list is put in order and shortened (`listed`): what
/// the search chose, whatever each reading costs to believe.
pub fn chosen_at(analysis: &Analysis, slices: &[Slice], at: usize, config: &OfferConfig) -> Vec<Label> {
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    let chosen = OfferPool::for_offers(&heard, config).map(|pool| offered_by_states(&heard, &pool, config));
    chosen.unwrap_or_default().into_iter().map(|(_, label, _)| label).collect()
}

/// Returns the readings offered at slice `at`, as `offered_at` does, each with the place of the reading it is an
/// option of: the options of one unsettled reading share a place (`by_states::unsettled`).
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

/// Returns what `offered_readings_at` returns, each reading with every hypothesis it is offered from: each that holds
/// it, or for another answer to an open question, each that holds a reading it answers.
pub fn offered_given_at(
    analysis: &Analysis,
    slices: &[Slice],
    at: usize,
    config: &OfferConfig,
) -> Vec<OfferedGiven> {
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    let Some(pool) = OfferPool::for_offers(&heard, config) else { return vec![] };
    let offered = offered_given(&heard, &pool, config);
    let places = unsettled_places(&heard, &offered);
    offered.into_iter().zip(places).map(|((givers, label, _), place)| (givers, label, place)).collect()
}

/// Returns what `offered_sourced` returns, each reading with every hypothesis it is offered from
/// (`offered_given_at`).
/// The readings are put in order after they are chosen, and those too costly to believe left out (`listed`); no score has a
/// part in choosing them.
pub fn offered_given(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Given> {
    let given = {
        let _unscored = crate::engine::unscored::forbid(true);
        given_by_states(heard, pool, config)
    };
    listed(heard, given, |(_, label, _)| *label)
}

/// Puts the readings chosen in order (`offers::order`) and leaves out those that cost too much to believe beside the cheapest
/// (`offers::order::cost`). Both are done once the readings are chosen, so that no score has a part in what is held.
fn listed<T>(heard: &Heard, chosen: Vec<T>, label: impl Fn(&T) -> Label) -> Vec<T> {
    if chosen.len() < 2 {
        return chosen;
    }
    let _ordering = crate::engine::unscored::ordering();
    let moment = Moment::of(heard);
    let chosen = ordered(&moment, chosen, &label);
    let labels: Vec<Label> = chosen.iter().map(label).collect();
    let costs = costs(heard, &moment, &labels);
    if trace::is_on() {
        left_out(&labels, &costs)
            .iter()
            .for_each(|(label, reason)| trace::offer_too_costly(heard.now(), *label, reason));
    }
    let kept = affordable(&costs);
    chosen.into_iter().zip(kept).filter_map(|(item, is_kept)| is_kept.then_some(item)).collect()
}

/// The readings chosen for the moment that cost too much to be offered, each with the reason in one sentence.
pub fn too_costly(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<LeftOut> {
    let chosen = {
        let _unscored = crate::engine::unscored::forbid(true);
        offered_by_states(heard, pool, config)
    };
    let labels: Vec<Label> = chosen.iter().map(|&(_, label, _)| label).collect();
    let _ordering = crate::engine::unscored::ordering();
    left_out(&labels, &costs(heard, &Moment::of(heard), &labels))
}

/// Returns the distinct readings of the slice heard now that `pool` offers.
pub fn offered_from(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Label> {
    offered_holders(heard, pool, config).into_iter().map(|(_, label)| label).collect()
}

/// Returns the readings that `offered_from` gives, in the order the comparisons give them (`offers::order`), each
/// with the first hypothesis of `pool` holding it: those the states and pasts give the moment, with no count or
/// margin (`by_states`).
pub fn offered_holders(
    heard: &Heard,
    pool: &OfferPool,
    config: &OfferConfig,
) -> Vec<(KeyHypothesisId, Label)> {
    offered_sourced(heard, pool, config).into_iter().map(|(h, label, _)| (h, label)).collect()
}

/// Returns what `offered_holders` returns, with the step of the offering that added each reading, in the order the
/// comparisons of `offers::order` give them.
pub fn offered_sourced(
    heard: &Heard,
    pool: &OfferPool,
    config: &OfferConfig,
) -> Vec<(KeyHypothesisId, Label, &'static str)> {
    let offered = {
        let _unscored = crate::engine::unscored::forbid(true);
        offered_by_states(heard, pool, config)
    };
    listed(heard, offered, |(_, label, _)| *label)
}

/// Returns the label that the hypothesis `hypothesis` gives the slice `at`.
pub fn reading_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<Label> {
    segment_at(analysis, hypothesis, at).map(|segment| segment.label())
}
