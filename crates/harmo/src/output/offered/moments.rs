//! What each reading offered at a moment hears arriving or beginning there: a cadence, a phrase ending,
//! a key change or a tonicization, judged as the readings stand `OfferConfig::settled_lag` after the moment.
//!
//! Each reading offered at a moment comes from the best hypothesis holding it, and that hypothesis's own
//! reading, heard from the start, decides what it hears there.

use crate::heard::Heard;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::closure::{OfferedHearing, hear_offered};
use crate::output::cadences::{CadenceContext, CadencePlaceOutput, place};
use crate::output::key::changes::{KeyChangeReading, key_change_reading};
use crate::output::offered::events::OfferedHearer;
use crate::output::phrases::PlaceOutput;
use crate::output::tonicizations::{TonicizationReading, tonicization_reading};
use crate::readers::modulation::{KeyChange, key_changes};
use crate::readers::phrase::melody::melody_of;
use crate::readers::tonicization::{Notation, Tonicization, tonicizations};
use crate::theory::label::Label;

/// The readings offered at one moment, each with what it hears there.
#[derive(Debug)]
pub struct OfferedMoment {
    /// The moment's slice.
    pub at: PlaceOutput,
    /// The slice after which the readings are judged.
    pub heard: PlaceOutput,
    /// The readings offered, in offer order.
    pub readings: Vec<HeardThere>,
}

/// What one reading offered at a moment hears arriving or beginning there.
#[derive(Debug)]
pub struct HeardThere {
    pub hearer: OfferedHearer,
    /// The cadences arriving at the moment: the one the reading hears, then those it may be heard to make in its
    /// place.
    pub cadences: Vec<CadencePlaceOutput>,
    pub ends_phrase: bool,
    /// The key changes whose first chord in the new key begins at the moment.
    pub key_changes: Vec<KeyChangeReading>,
    /// The tonicizations whose first chord begins at the moment.
    pub tonicizations: Vec<TonicizationReading>,
}

/// Returns, for each slice, what the readings offered there hear at it, as they stand the settled lag after it.
pub fn offered_moments(context: &CadenceContext) -> Vec<OfferedMoment> {
    let (analysis, slices, lag) = (context.analysis, context.slices, context.config.settled_lag);
    let melody = melody_of(context.score);
    let moments = Heard::moments(analysis, slices, lag);
    let moments = moments.map(|heard| heard.with_score(&melody, &context.score.measures));
    moments.map(|heard| offered_moment(context, &heard)).collect()
}

/// Returns what the readings offered at the moment of `heard` hear there, as they stand when `heard` ends.
pub fn offered_moment(context: &CadenceContext, heard: &Heard) -> OfferedMoment {
    let hearings = hear_offered(std::iter::once(*heard), context.config).remove(0);
    let best = |heard: &Heard| OfferPool::for_offers(heard, context.config).map_or(0.0, |pool| pool.best);
    let recall_lag = context.config.recall_lag.unwrap_or(context.config.offer_lag);
    let bests = (best(heard), best(&heard.earlier(recall_lag)));
    let readings = hearings
        .iter()
        .enumerate()
        .map(|(index, hearing)| {
            let best = if hearing.recalled { bests.1 } else { bests.0 };
            heard_there(context, heard, hearing, (index + 1, best))
        })
        .collect();
    OfferedMoment { at: place_of(context, heard.now()), heard: place_of(context, heard.last()), readings }
}

fn place_of(context: &CadenceContext, slice: usize) -> PlaceOutput {
    let measure = context.score.measures[context.slices[slice].measure].number.clone();
    PlaceOutput { slice, time: context.slices[slice].start, measure }
}

/// Describes what one offered reading hears at the moment, given its rank in the offer list and the best score.
fn heard_there(
    context: &CadenceContext,
    heard: &Heard,
    hearing: &OfferedHearing,
    (rank, best): (usize, f32),
) -> HeardThere {
    let segments = heard.segments_of(hearing.hypothesis);
    let chords: Vec<Label> = segments.iter().map(|segment| segment.label).collect();
    let begins_now = |index: usize| segments[index].slices.0 == heard.now();
    let turns = tonicizations(&chords);
    let changes = key_changes(&chords);
    let is_heard = |change: &&KeyChange| begins_now(change.at) && !is_way_through_area(change, &turns);
    HeardThere {
        hearer: OfferedHearer {
            rank,
            key: hearing.label.key.name(),
            figure: hearing.label.figure(),
            score_gap: best
                - OfferPool::for_offers(heard, context.config)
                    .map_or(heard.score(hearing.hypothesis), |pool| pool.score(heard, hearing.hypothesis)),
            recalled: hearing.recalled,
        },
        cadences: hearing.cadences_now().map(|cadence| place(context, &cadence)).collect(),
        ends_phrase: hearing.ends_phrase,
        key_changes: changes
            .iter()
            .filter(is_heard)
            .map(|change| key_change_reading(heard.bars(), &segments, change))
            .collect(),
        tonicizations: turns
            .iter()
            .filter(|turn| begins_now(turn.first))
            .map(|turn| tonicization_reading(heard.bars(), &segments, turn))
            .collect(),
    }
}

/// Reports whether a key change is the way into or out of a brief key area that the same reading hears as a
/// tonicization, where the key around the area stays.
fn is_way_through_area(change: &KeyChange, turns: &[Tonicization]) -> bool {
    turns.iter().any(|turn| {
        let keys = [turn.home, turn.key];
        let is_between = keys.contains(&change.from) && keys.contains(&change.to);
        let is_at_edge = change.at == turn.first || change.at == turn.last + 1;
        turn.notation == Notation::BriefKeyArea && is_between && is_at_edge
    })
}
