//! The readings offered for a moment: those the search gives it (`by_states`).

use crate::engine::decision::{Decided, Kept};
use crate::engine::history::segment_at;
use crate::engine::layers::ranking::Ranking;
use crate::engine::model::{Function, KeyHypothesisId};
use crate::engine::search::Analysis;
use crate::heard::{Heard, lagged_slice};
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::BassHeard;
use crate::offers::layer::ChordName;
use crate::offers::offer::filter::Unheard;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offer::pool::reasons::{LeftOut, Offered};
use crate::offers::offered::before_look_back::{led_to, ranked_of};
use crate::offers::offered::by_states::unsettled::unsettled_places;
use crate::offers::offered::by_states::{ByStates, Given, given_by_states};
use crate::offers::offered::from_home::named_from_home;
use crate::offers::offered::left_behind::{LeftBehind, how_left, withhold};
use crate::offers::offered::reasons::NotOffered;
use crate::offers::order::cost::{
    Affordable, ByCost, Cost, CostsMore, TooCostly, by_cost, costs, costs_from_home, margin, reasons,
};
use crate::offers::order::{Moment, put_in_order};
use crate::rules::grounds::HeardNote;
use crate::score::slicing::Slice;
use crate::theory::label::Label;
use std::sync::Arc;

/// Returns the beam as it stood `lag` quarter notes after the slice `at` began, best first.
pub fn lagged_beam(analysis: &Analysis, slices: &[Slice], at: usize, lag: f64) -> Option<Ranking<Function>> {
    analysis.layers.key.ranking(lagged_slice(slices, at, lag))
}

pub fn offered_at(analysis: &Analysis, slices: &[Slice], at: usize, config: &OfferConfig) -> Vec<Label> {
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    listing(&heard, config).map_or(vec![], |listing| listing.labels().collect())
}

/// The readings offered at a moment, in order, each with its rank, which readings that no comparison tells apart share.
pub struct Listing {
    given: Vec<Given>,
    ranks: Vec<usize>,
    /// The place of each among them as they were chosen, before they were put in order. Those that no comparison tells apart stay in
    /// that order.
    chosen_at: Box<[usize]>,
    /// The hypotheses of the pool they were chosen from, in its order.
    pool: Box<[KeyHypothesisId]>,
    basses_elsewhere: Box<[Option<BassElsewhere>]>,
}

/// What a listing takes from the pool that its readings were chosen from: its hypotheses, and the bass of each reading where that isn't
/// the lowest note at the moment.
struct PoolRead {
    pool: Box<[KeyHypothesisId]>,
    basses_elsewhere: Vec<Option<BassElsewhere>>,
}

/// A bass that a chord is heard over at a moment where it isn't the lowest note, and how.
pub type BassElsewhere = (BassHeard, HeardNote);

impl Listing {
    /// Puts the readings of the moment heard, which come as they were chosen, in order.
    fn in_order(heard: &Heard, chosen: Vec<Given>, from: PoolRead, config: &OfferConfig) -> Listing {
        let mut given: Vec<(usize, Given)> = chosen.into_iter().enumerate().collect();
        let ranks = ranks_in_order(heard, &mut given, |(_, given)| given, config);
        let (chosen_at, given): (Vec<usize>, Vec<Given>) = given.into_iter().unzip();
        let PoolRead { pool, basses_elsewhere: of_chosen } = from;
        let basses_elsewhere = chosen_at.iter().map(|&at| of_chosen[at]).collect();
        Listing { given, ranks, chosen_at: chosen_at.into(), pool, basses_elsewhere }
    }

    /// The readings as they were chosen, before they were put in order, and what was read of the pool for them.
    fn as_chosen(&self) -> (Vec<Given>, PoolRead) {
        let mut places: Vec<usize> = (0..self.given.len()).collect();
        places.sort_by_key(|&place| self.chosen_at[place]);
        let basses_elsewhere = places.iter().map(|&place| self.basses_elsewhere[place]).collect();
        let given = places.iter().map(|&place| self.given[place].clone()).collect();
        (given, PoolRead { pool: self.pool.clone(), basses_elsewhere })
    }

    /// The readings, each with every hypothesis it is offered from and why.
    pub fn given(&self) -> &[Given] {
        &self.given
    }

    /// The readings, each with the first hypothesis it is offered from.
    pub fn holders(&self) -> impl Iterator<Item = (KeyHypothesisId, Label)> + '_ {
        self.given.iter().map(|given| (given.first(), given.label()))
    }

    pub fn labels(&self) -> impl Iterator<Item = Label> + '_ {
        self.given.iter().map(Given::label)
    }

    pub fn pool(&self) -> &[KeyHypothesisId] {
        &self.pool
    }

    pub fn ranks(&self) -> &[usize] {
        &self.ranks
    }

    /// For each reading, the bass that it is offered over, where that isn't the lowest note at the moment.
    pub fn basses_elsewhere(&self) -> impl Iterator<Item = Option<BassElsewhere>> + '_ {
        self.basses_elsewhere.iter().copied()
    }

    /// The readings that share the first rank.
    pub fn ranked_first(&self) -> impl Iterator<Item = Label> + '_ {
        self.labels().zip(&self.ranks).filter(|&(_, &rank)| rank == 0).map(|(label, _)| label)
    }

    /// The readings that rank first once those are left aside that only the music around lets in (`Given::is_from_around`). They name
    /// another bass or a chord that goes on beside the chord heard at the moment, from which the listener hears the keys come and go. Nor does
    /// ii°6/VII in B♭ minor, which says which chord comes next, take the listener out of A♭ major, where the chord is ii°6.
    pub fn first_in_itself(&self) -> impl Iterator<Item = Label> + '_ {
        let others = || self.given.iter().zip(&self.ranks).filter(|(given, _)| !given.is_from_around());
        let first = others().map(|(_, rank)| *rank).min();
        others().filter(move |&(_, &rank)| Some(rank) == first).map(|(given, _)| given.label())
    }
}

/// Returns the readings offered of the slice heard now, found once for the analysis, or `None` if no state is held. They are
/// put in order after they are chosen, and those too costly to believe left out (`listed`); no score has a part in choosing them.
pub fn listing(heard: &Heard, config: &OfferConfig) -> Option<Arc<Listing>> {
    heard.shared_pools().listings.get_or_find(heard, config.offers(), || {
        if config.keeps_keys {
            return Some(keeping_key(heard, listing(heard, &config.unkept())?, config));
        }
        let before = listing_before_home(heard, config)?;
        let named = named_from_home(heard, &before.given, config);
        if named.is_empty() {
            return Some(before);
        }
        let _ordering = crate::engine::unscored::ordering();
        let (mut given, mut from) = before.as_chosen();
        let (named, _) = affordable_names(heard, named, given.iter(), (false, costs_from_home));
        if named.is_empty() {
            return Some(before);
        }
        let pool = OfferPool::for_offers(heard, config)?;
        for (name, _) in named.into_items() {
            from.basses_elsewhere.push(bass_elsewhere(&pool, &name.label()));
            given.push(name);
        }
        Some(Arc::new(Listing::in_order(heard, given, from, config)))
    })
}

/// Returns what `listing` does, before any chord is named from a home key that goes on beneath (`from_home`), which is found from
/// these readings.
pub fn listing_before_home(heard: &Heard, config: &OfferConfig) -> Option<Arc<Listing>> {
    heard.shared_pools().listings_before_home.get_or_find(heard, config.offers(), || {
        if config.keeps_keys {
            return Some(keeping_key(heard, listing_before_home(heard, &config.unkept())?, config));
        }
        let pool = OfferPool::for_offers(heard, config)?;
        Some(Arc::new(listing_from(heard, &pool, false, config)))
    })
}

/// Puts the readings of `unkept`, which are in the order that they have where no key is kept, in the order in which the moment offers
/// them. That is the same order unless the moment keeps the key in which it was first heard.
fn keeping_key(heard: &Heard, unkept: Arc<Listing>, config: &OfferConfig) -> Arc<Listing> {
    let _ordering = crate::engine::unscored::ordering();
    if unkept.given.len() < 2 || !Moment::of(heard, config).keys.keeps_key() {
        return unkept;
    }
    let (chosen, from) = unkept.as_chosen();
    Arc::new(Listing::in_order(heard, chosen, from, config))
}

/// Returns the readings that would share the first rank among those `listing` gives if the moment didn't keep the key in which it was
/// first heard, or `None` if no state is held.
pub fn ranked_first_unkept(heard: &Heard, config: &OfferConfig) -> Option<Vec<Label>> {
    listing(heard, &config.unkept()).map(|listing| listing.ranked_first().collect())
}

fn listing_from(heard: &Heard, pool: &OfferPool, from_home: bool, config: &OfferConfig) -> Listing {
    let chosen = chosen(heard, pool, config).given;
    let (listed, _) = listed((heard, pool), chosen, (false, from_home), config);
    let mut hypotheses: Vec<KeyHypothesisId> = pool.hypotheses().collect();
    // Those that give the moment several readings come once for each.
    hypotheses.dedup();
    let given: Vec<Given> = listed.into_items().into_iter().map(|(given, _)| given).collect();
    let basses_elsewhere = given.iter().map(|given| bass_elsewhere(pool, &given.label())).collect();
    Listing::in_order(heard, given, PoolRead { pool: hypotheses.into(), basses_elsewhere }, config)
}

/// Returns the bass that a reading is offered over, where the pool offers it, or the same chord named in another key, over one
/// that isn't lowest at the moment.
fn bass_elsewhere(pool: &OfferPool, label: &Label) -> Option<BassElsewhere> {
    let borne_out = |is_it: &dyn Fn(&Label) -> bool| {
        pool.readings().find_map(|((_, offered), why)| match why {
            Offered::BorneOut { bass, notes, .. } if is_it(offered) => Some((*bass, notes.bass)),
            _ => None,
        })
    };
    let is_same_chord = |other: &Label| ChordName::of(other) == ChordName::of(label);
    let is_elsewhere = |(bass, _): &BassElsewhere| match bass {
        BassHeard::AtMoment | BassHeard::TonicPedal => false,
        BassHeard::LedChord
        | BassHeard::Leading
        | BassHeard::UnderFigure
        | BassHeard::UnderLine
        | BassHeard::ToCome
        | BassHeard::Entering
        | BassHeard::Suspended => true,
    };
    borne_out(&|other| other == label).or_else(|| borne_out(&is_same_chord)).filter(is_elsewhere)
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
    let Some(listing) = listing(&heard, config) else { return vec![] };
    let places = unsettled_places(&heard, listing.given());
    listing.given().iter().cloned().zip(places).collect()
}

/// What the offering decided of the readings that the states held give a moment, past the pool (`OfferPool::left_out`).
pub struct Offering {
    /// The readings offered, as `listing` gives them, each with why the cheapest does not keep it out.
    pub offered: Kept<Given, Affordable>,
    /// Those left out for a member of their chord that has not sounded, each with its hypothesis.
    pub lacking: Vec<((KeyHypothesisId, Label), Unheard)>,
    /// Those left out beside the others of the list, as too costly to believe or in a key left behind.
    pub not_listed: Vec<(Given, NotOffered)>,
}

/// Decides which readings to offer, as `listing` does, and returns those left out as well, each with why.
pub fn offering(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Offering {
    let ByStates { given, lacking } = chosen(heard, pool, config);
    let (mut offered, not_listed) = listed((heard, pool), given, (true, true), config);
    ranks_in_order(heard, offered.as_mut_slice(), |(given, _)| given, config);
    Offering { offered, lacking, not_listed }
}

fn chosen(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> ByStates {
    let _unscored = crate::engine::unscored::forbid(true);
    given_by_states(heard, pool, config)
}

/// A reading whose cost is weighed: one chosen, or one that others are only compared with, such as a reading left out only since
/// its chord has let go of its root or seventh (`LeftOut::LetGo`), which still shows how well the notes around the moment can be
/// accounted for.
enum Weighed {
    Chosen(Given),
    Yardstick { label: Label, sets_limit: bool },
}

impl Weighed {
    fn label(&self) -> Label {
        match self {
            Weighed::Chosen(given) => given.label(),
            Weighed::Yardstick { label, .. } => *label,
        }
    }

    /// Whether other readings are left out for costing more than this one. None is for costing more than a dominant heard without
    /// its third, which itself asks the listener to suppose a note.
    fn sets_limit(&self) -> bool {
        match self {
            Weighed::Chosen(given) => !given.lacks_third(),
            Weighed::Yardstick { sets_limit, .. } => *sets_limit,
        }
    }

    fn chosen(self) -> Option<Given> {
        match self {
            Weighed::Chosen(given) => Some(given),
            Weighed::Yardstick { .. } => None,
        }
    }
}

/// The readings listed (`listed`) and those left out, each with the reason.
type Listed = (Kept<Given, Affordable>, Vec<(Given, NotOffered)>);

/// Leaves out the readings chosen that cost too much to believe beside the cheapest (`offers::order::cost`), then those in a key
/// left behind (`left_behind`). All is done once the readings are chosen, so that no score has a part in what is held. Those left out are
/// returned only where `tells` is set. Chords are named from home where `from_home` is. The others are still to be put in order
/// (`ranks_in_order`).
fn listed(
    (heard, pool): (&Heard, &OfferPool),
    chosen: Vec<Given>,
    (tells, from_home): (bool, bool),
    config: &OfferConfig,
) -> Listed {
    let _ordering = crate::engine::unscored::ordering();
    let (mut kept, mut not_listed) = affordable((heard, pool), chosen, tells);
    let (led, mut too_costly) = led_to_dominants((heard, pool), &kept, tells, config);
    for (given, why) in led.into_items() {
        kept.add(given, why);
    }
    if from_home {
        let given: Vec<Given> = kept.iter().map(|(given, _)| given.clone()).collect();
        let named = named_from_home(heard, &given, config);
        let (named, dearer) = affordable_names(heard, named, givens(&kept), (tells, costs_from_home));
        for (given, why) in named.into_items() {
            kept.add(given, why);
        }
        too_costly.extend(dearer);
    }
    not_listed.retain(|(given, _)| !kept.iter().any(|(other, _)| other.label() == given.label()));
    not_listed.extend(too_costly);
    (kept, not_listed)
}

fn givens(kept: &Kept<Given, Affordable>) -> impl Iterator<Item = &Given> {
    kept.iter().map(|(given, _)| given)
}

/// Puts the readings of the moment heard in order (`offers::order`), and returns the rank of each.
fn ranks_in_order<T>(
    heard: &Heard,
    readings: &mut [T],
    given: impl Fn(&T) -> &Given,
    config: &OfferConfig,
) -> Vec<usize> {
    if readings.len() < 2 {
        return vec![0; readings.len()];
    }
    let _ordering = crate::engine::unscored::ordering();
    put_in_order(&Moment::of(heard, config), readings, |reading| {
        let given = given(reading);
        (given.label(), given.is_over_bass_around())
    })
}

/// The chords of the readings kept, named in the keys to which they lead (`before_look_back::led_to`), where that costs no more
/// beside the readings kept than those may; and those that cost more, where `tells` is set.
fn led_to_dominants(
    (heard, pool): (&Heard, &OfferPool),
    kept: &Kept<Given, Affordable>,
    tells: bool,
    config: &OfferConfig,
) -> (Kept<Given, Affordable>, Vec<(Given, NotOffered)>) {
    let given = |label: &Label| kept.iter().map(|(given, _)| given).find(|given| given.label() == *label);
    let readings: Vec<Label> = kept.iter().map(|(given, _)| given.label()).collect();
    let own = ranked_of(heard, pool, &readings, config);
    let named = led_to(heard, &own, tells, config).into_iter().filter(|(name, _, _)| given(name).is_none());
    let named: Vec<Given> = named
        .filter_map(|(name, renamed, question)| Some(given(&renamed)?.renamed(name, question)))
        .collect();
    let (explaining, named): (Vec<Given>, Vec<Given>) =
        named.into_iter().partition(Given::explains_every_note);
    let (mut named, too_costly) =
        affordable_names(heard, named, givens(kept), (tells, |moment, labels, _| costs(moment, labels)));
    for (given, why) in
        Decided::each(explaining, |_| Ok::<_, TooCostly>(Affordable { more: 0.0 })).kept.into_items()
    {
        named.add(given, why);
    }
    (named, too_costly)
}

/// What each reading costs, given how many of them are new names for chords (`costs`).
type CostsOf = fn(&Moment, &[Label], usize) -> Vec<Cost>;

/// The new names for chords of the readings kept that cost no more beside those than they may, and those that cost more, where
/// `tells` is set.
fn affordable_names<'a>(
    heard: &Heard,
    named: Vec<Given>,
    kept: impl Iterator<Item = &'a Given>,
    (tells, costs_of): (bool, CostsOf),
) -> (Kept<Given, Affordable>, Vec<(Given, NotOffered)>) {
    if named.is_empty() {
        return (Decided::each(named, |_| Ok::<_, TooCostly>(Affordable { more: 0.0 })).kept, Vec::new());
    }
    let moment = Moment::alone(heard);
    let count = named.len();
    let mut readings: Vec<Weighed> = named.into_iter().map(Weighed::Chosen).collect();
    let yardstick =
        |given: &Given| Weighed::Yardstick { label: given.label(), sets_limit: !given.lacks_third() };
    readings.extend(kept.map(yardstick));
    let labels: Vec<Label> = readings.iter().map(Weighed::label).collect();
    let decided = by_cost(readings, costs_of(&moment, &labels, count), Weighed::sets_limit);
    let told = if tells {
        reasons((heard, &moment), &decided, Weighed::label, Weighed::sets_limit)
    } else {
        Vec::new()
    };
    let of_named = |(weighed, reason): (&Weighed, CostsMore)| match weighed {
        Weighed::Chosen(given) => Some((given.clone(), NotOffered::TooCostly(reason))),
        Weighed::Yardstick { .. } => None,
    };
    let too_costly = told.into_iter().filter_map(of_named).collect();
    (decided.kept.filter_map(|(weighed, _)| weighed.chosen()), too_costly)
}

/// The readings that `listed` lists, before they are put in order.
pub fn affordable_labels(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Label> {
    let (kept, _) = affordable((heard, pool), chosen(heard, pool, config).given, false);
    kept.iter().map(|(given, _)| given.label()).collect()
}

/// Leaves out the readings that `listed` leaves out.
fn affordable(
    (heard, pool): (&Heard, &OfferPool),
    chosen: Vec<Given>,
    tells: bool,
) -> (Kept<Given, Affordable>, Vec<(Given, NotOffered)>) {
    if chosen.len() < 2 {
        let kept = Decided::each(chosen, |_| Ok::<_, TooCostly>(Affordable { more: 0.0 })).kept;
        return (kept, Vec::new());
    }
    let moment = Moment::alone(heard);
    let yardsticks = yardsticks(pool, &chosen);
    let readings = chosen.into_iter().map(Weighed::Chosen);
    let decided = decided_by_cost(&moment, readings.collect(), yardsticks);
    let told = if tells {
        reasons((heard, &moment), &decided, Weighed::label, Weighed::sets_limit)
    } else {
        Vec::new()
    };
    let of_chosen = |(weighed, reason): (&Weighed, CostsMore)| match weighed {
        Weighed::Chosen(given) => Some((given.clone(), NotOffered::TooCostly(reason))),
        Weighed::Yardstick { .. } => None,
    };
    let mut not_listed: Vec<(Given, NotOffered)> = told.into_iter().filter_map(of_chosen).collect();
    let decided = withhold(heard, decided.kept.filter_map(|(weighed, _)| weighed.chosen()));
    let left_behind = decided.left_out.into_iter().filter(|_| tells);
    let how = |why: LeftBehind| NotOffered::LeftBehind(why, how_left(heard, &why));
    not_listed.extend(left_behind.map(|(given, why)| (given, how(why))));
    (decided.kept.with_reasons(|_, (affordable, ())| affordable), not_listed)
}

/// The readings that the pool leaves out only since their chord has let go of its root or seventh, each once, besides those
/// chosen.
fn yardsticks(pool: &OfferPool, chosen: &[Given]) -> Vec<Label> {
    let mut labels: Vec<Label> = Vec::new();
    for ((_, label), why) in pool.left_out() {
        if matches!(why, LeftOut::LetGo(_))
            && !labels.contains(&label)
            && !chosen.iter().any(|given| given.label() == label)
        {
            labels.push(label);
        }
    }
    labels
}

/// Decides which readings can compete with the cheapest, the yardsticks among them, or where no reading chosen can, with the
/// cheapest of those chosen.
fn decided_by_cost(moment: &Moment, mut readings: Vec<Weighed>, yardsticks: Vec<Label>) -> ByCost<Weighed> {
    let count = readings.len();
    readings.extend(yardsticks.into_iter().map(|label| Weighed::Yardstick { label, sets_limit: true }));
    let labels: Vec<Label> = readings.iter().map(Weighed::label).collect();
    let mut costs = costs(moment, &labels);
    let total = |costs: &[Cost]| costs.iter().map(Cost::total).fold(f64::INFINITY, f64::min);
    if total(&costs[..count]) - total(&costs) >= margin() {
        readings.truncate(count);
        costs.truncate(count);
    }
    by_cost(readings, costs, Weighed::sets_limit)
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
    // Only the pool from which readings are offered has futures (`OfferPool::for_offers`).
    match pool.has_futures() {
        true => listing(heard, config).map_or(vec![], |listing| listing.holders().collect()),
        false => listing_from(heard, pool, true, config).holders().collect(),
    }
}

/// Returns the label that the hypothesis `hypothesis` gives the slice `at`.
pub fn reading_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<Label> {
    segment_at(analysis, hypothesis, at).map(|segment| segment.label())
}
