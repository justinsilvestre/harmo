//! What each reading offered at a moment hears arriving or beginning there: a cadence, a phrase ending or a tonicization, and
//! the turns to another key heard there, judged as the readings stand `OfferConfig::settled_lag` after the moment.
//!
//! The tonicizations of a reading are those of the first hypothesis holding it, heard from the start.

use crate::heard::Heard;
use crate::offers::offered::closure::{OfferedHearing, hear_offered};
use crate::offers::offered::key_changes::{Turn, turns};
use crate::offers::order::tied_groups;
use crate::output::cadences::{CadenceContext, CadencePlaceOutput, place};
use crate::output::offered::events::OfferedHearer;
use crate::output::phrases::PlaceOutput;
use crate::output::tonicizations::{TonicizationReading, tonicization_reading};
use crate::readers::tonicization::tonicizations;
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
    /// The turns to another key heard at the moment, from which the key changes offered are made.
    pub turns: Vec<Turn>,
}

/// What one reading offered at a moment hears arriving or beginning there.
#[derive(Debug)]
pub struct HeardThere {
    pub hearer: OfferedHearer,
    /// The cadences arriving at the moment: the one the reading hears, then those it may be heard to make in its
    /// place.
    pub cadences: Vec<CadencePlaceOutput>,
    pub ends_phrase: bool,
    /// The tonicizations whose first chord begins at the moment.
    pub tonicizations: Vec<TonicizationReading>,
}

/// Returns, for each slice, what the readings offered there hear at it, as they stand the settled lag after it.
pub fn offered_moments(context: &CadenceContext) -> Vec<OfferedMoment> {
    let (analysis, slices, lag) = (context.analysis, context.slices, context.config.settled_lag);
    let moments = Heard::moments(analysis, slices, lag);
    let moments = moments.map(|heard| heard.with_bars(&context.score.measures));
    moments.map(|heard| offered_moment(context, &heard)).collect()
}

/// Returns what the readings offered at the moment of `heard` hear there, as they stand when `heard` ends.
pub fn offered_moment(context: &CadenceContext, heard: &Heard) -> OfferedMoment {
    let hearings = hear_offered(std::iter::once(*heard), context.config).remove(0);
    let labels: Vec<Label> = hearings.iter().map(|hearing| hearing.label).collect();
    let ranks = tied_groups(heard, &labels);
    let shared = |rank: usize| ranks.iter().filter(|&&r| r == rank).count() > 1;
    let readings = hearings
        .iter()
        .zip(&ranks)
        .map(|(hearing, &rank)| heard_there(context, heard, hearing, (rank + 1, shared(rank))))
        .collect();
    let turns = turns(heard, context.config);
    OfferedMoment {
        at: place_of(context, heard.now()),
        heard: place_of(context, heard.last()),
        readings,
        turns,
    }
}

fn place_of(context: &CadenceContext, slice: usize) -> PlaceOutput {
    let measure = context.score.measures[context.slices[slice].measure].number.clone();
    PlaceOutput { slice, time: context.slices[slice].start, measure }
}

/// Describes what one offered reading hears at the moment, given its rank among the readings offered and whether
/// another shares it.
fn heard_there(
    context: &CadenceContext,
    heard: &Heard,
    hearing: &OfferedHearing,
    (rank, shares_rank): (usize, bool),
) -> HeardThere {
    let segments = heard.segments_of(hearing.hypothesis);
    let chords: Vec<Label> = segments.iter().map(|segment| segment.label).collect();
    let begins_now = |index: usize| segments[index].slices.0 == heard.now();
    let tonicized = tonicizations(&chords);
    HeardThere {
        hearer: OfferedHearer {
            rank,
            shares_rank,
            key: hearing.label.key.name(),
            figure: hearing.label.figure(),
        },
        cadences: hearing.cadences_now().map(|cadence| place(context, &cadence)).collect(),
        ends_phrase: hearing.ends_phrase,
        tonicizations: tonicized
            .iter()
            .filter(|turn| begins_now(turn.first))
            .map(|turn| tonicization_reading(heard.bars(), &segments, turn))
            .collect(),
    }
}
