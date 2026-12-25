//! The readings offered for a moment: those the search gives it (`by_states`).

use crate::engine::decision::{Decided, Kept};
use crate::engine::history::segment_at;
use crate::engine::layers::ranking::Ranking;
use crate::engine::model::{Function, KeyHypothesisId};
use crate::engine::search::Analysis;
use crate::engine::search::listener::trace;
use crate::heard::{Heard, lagged_slice};
use crate::offers::config::OfferConfig;
use crate::offers::offer::filter::Unheard;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::by_states::unsettled::unsettled_places;
use crate::offers::offered::by_states::{ByStates, Given, given_by_states};
use crate::offers::offered::left_behind::withhold;
use crate::offers::offered::reasons::NotOffered;
use crate::offers::order::cost::{Affordable, ByCost, TooCostly, by_cost, costs, reasons};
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
    let chosen =
        OfferPool::for_offers(&heard, config).map(|pool| given_by_states(&heard, &pool, config).given);
    chosen.unwrap_or_default().iter().map(Given::label).collect()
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
    given.iter().map(|(given, place)| (given.first(), given.label(), *place)).collect()
}

/// A reading offered with every hypothesis it is offered from and why (`by_states::Given`), and the place of the reading
/// it is an option of.
pub type OfferedGiven = (Given, usize);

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
    offered.into_iter().zip(places).collect()
}

/// Returns the readings offered of the slice heard now, each with every hypothesis it is offered from and why.
/// The readings are put in order after they are chosen, and those too costly to believe left out (`listed`); no score has a
/// part in choosing them.
pub fn offered_given(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Given> {
    let (listed, _) = listed(heard, chosen(heard, pool, config).given, trace::is_on());
    listed.into_items().into_iter().map(|(given, _)| given).collect()
}

/// What the offering decided of the readings that the states held give a moment, past the pool (`OfferPool::left_out`).
pub struct Offering {
    /// The readings offered, as `offered_given` returns them, each with why the cheapest does not keep it out.
    pub offered: Kept<Given, Affordable>,
    /// Those left out for a member of their chord that has not sounded, each with its hypothesis.
    pub lacking: Vec<((KeyHypothesisId, Label), Unheard)>,
    /// Those left out beside the others of the list, as too costly to believe or in a key left behind.
    pub not_listed: Vec<(Given, NotOffered)>,
}

/// Decides which readings to offer, as `offered_given` does, and returns those left out as well, each with why.
pub fn offering(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Offering {
    let ByStates { given, lacking } = chosen(heard, pool, config);
    let (offered, not_listed) = listed(heard, given, true);
    Offering { offered, lacking, not_listed }
}

fn chosen(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> ByStates {
    let _unscored = crate::engine::unscored::forbid(true);
    given_by_states(heard, pool, config)
}

/// Puts the readings chosen in order (`offers::order`) and leaves out those that cost too much to believe beside the cheapest
/// (`offers::order::cost`), then those in a key left behind (`left_behind`). All is done once the readings are chosen, so that
/// no score has a part in what is held. Where `tells` is set, returns those left out too, each with the reason.
fn listed(
    heard: &Heard,
    chosen: Vec<Given>,
    tells: bool,
) -> (Kept<Given, Affordable>, Vec<(Given, NotOffered)>) {
    if chosen.len() < 2 {
        let kept = Decided::each(chosen, |_| Ok::<_, TooCostly>(Affordable { more: 0.0 })).kept;
        return (kept, Vec::new());
    }
    let _ordering = crate::engine::unscored::ordering();
    let moment = Moment::of(heard);
    let decided = decided_by_cost(heard, &moment, ordered(&moment, chosen, Given::label));
    let told = if tells { reasons(&decided, Given::label) } else { Vec::new() };
    let mut not_listed: Vec<(Given, NotOffered)> =
        told.into_iter().map(|(given, reason)| (given.clone(), NotOffered::TooCostly(reason))).collect();
    let decided = withhold(heard, decided.kept.map(|(given, _)| given));
    let left_behind = decided.left_out.into_iter().filter(|_| tells);
    not_listed.extend(left_behind.map(|(given, why)| (given, NotOffered::LeftBehind(why))));
    for (given, why) in &not_listed {
        trace::offer_not_listed(heard.now(), (given.first(), given.label()), why);
    }
    (decided.kept.with_reasons(|_, (affordable, ())| affordable), not_listed)
}

fn decided_by_cost(heard: &Heard, moment: &Moment, readings: Vec<Given>) -> ByCost<Given> {
    let labels: Vec<Label> = readings.iter().map(Given::label).collect();
    by_cost(readings, costs(heard, moment, &labels))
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
    offered_given(heard, pool, config).iter().map(|given| (given.first(), given.label())).collect()
}

/// Returns the label that the hypothesis `hypothesis` gives the slice `at`.
pub fn reading_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<Label> {
    segment_at(analysis, hypothesis, at).map(|segment| segment.label())
}
