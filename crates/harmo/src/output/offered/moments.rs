//! What each reading offered at a moment hears arriving or beginning there: a cadence, a phrase ending,
//! a key change or a tonicization, judged as the readings stand `OfferConfig::settled_lag` after the moment.
//!
//! Each reading offered at a moment comes from the first hypothesis holding it, and that hypothesis's own
//! reading, heard from the start, decides what it hears there.

use crate::heard::Heard;
use crate::offers::offered::closure::{OfferedHearing, hear_offered};
use crate::offers::offered::key_changes::key_changes_now;
use crate::offers::order::tied_groups;
use crate::output::cadences::{CadenceContext, CadencePlaceOutput, place};
use crate::output::key::changes::{KeyChangeReading, key_change_reading};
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
    /// The slice whose beam the readings are read from. `SliceOutput::given_slice` tells when they can be given.
    pub heard: PlaceOutput,
    /// The readings offered, in offer order.
    pub readings: Vec<HeardThere>,
}

/// What one reading offered at a moment hears arriving or beginning there.
#[derive(Debug)]
pub struct HeardThere {
    pub hearer: OfferedHearer,
    /// The reading itself, which `hearer` names.
    pub label: Label,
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
    let moments = Heard::moments(analysis, slices, lag);
    let moments = moments.map(|heard| heard.with_bars(&context.score.measures));
    moments.map(|heard| offered_moment(context, &heard)).collect()
}

/// Returns what the readings offered at the moment of `heard` hear there, as they stand when `heard` ends.
pub fn offered_moment(context: &CadenceContext, heard: &Heard) -> OfferedMoment {
    let hearings = hear_offered(std::iter::once(*heard), context.config).remove(0);
    let labels: Vec<Label> = hearings.iter().map(|hearing| hearing.label).collect();
    let ranks = tied_groups(heard, &labels, context.config);
    let shared = |rank: usize| ranks.iter().filter(|&&r| r == rank).count() > 1;
    let readings = hearings
        .iter()
        .zip(&ranks)
        .map(|(hearing, &rank)| heard_there(context, heard, hearing, (rank + 1, shared(rank))))
        .collect();
    OfferedMoment { at: place_of(context, heard.now()), heard: place_of(context, heard.last()), readings }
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
    let turns = tonicizations(&chords);
    HeardThere {
        hearer: OfferedHearer {
            rank,
            shares_rank,
            key: hearing.label.key.name(),
            figure: hearing.label.figure(),
        },
        label: hearing.label,
        cadences: hearing.cadences_now().map(|cadence| place(context, &cadence)).collect(),
        ends_phrase: hearing.ends_phrase,
        key_changes: key_changes_now(heard, &segments)
            .iter()
            .map(|change| key_change_reading(heard.bars(), &segments, change))
            .collect(),
        tonicizations: turns
            .iter()
            .filter(|turn| begins_now(turn.first))
            .map(|turn| tonicization_reading(heard.bars(), &segments, turn))
            .collect(),
    }
}
