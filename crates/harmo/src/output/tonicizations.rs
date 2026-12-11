//! The tonicizations of the analysis document: those of the reading ranked first at the end, each with what decided it,
//! and those of the readings held after each slice.
//!
//! A tonicization is a stretch that turns toward another key and is heard within the key around it.
//! The list is read from each reading as it stands and changes nothing in it.

use super::cadences::CadenceContext;
use super::cadences::held::extend_runs;
use super::offered::events::{OfferedEvent, offered_events};
use super::offered::moments::{HeardThere, OfferedMoment};
use super::phrases::PlaceOutput;
use crate::engine::path::{SegmentReading, settled_segments};
use crate::heard::Heard;
use crate::readers::Finding;
use crate::readers::tonicization::trace::trace_tonicization;
use crate::readers::tonicization::{Notation, Tonicization, tonicizations};
use crate::score::model::Measure;
use crate::score::slicing::measure_at;
use crate::theory::label::Label;
use serde::Serialize;

#[derive(Serialize)]
pub struct TonicizationsOutput {
    /// The tonicizations of the reading ranked first at the end, in time order.
    pub top: Vec<TonicizationOutput>,
    /// Every tonicization that the reading held after some slice has, with the moments at which it is held.
    pub held: Vec<HeldTonicizationOutput>,
    /// The tonicizations that the readings offered where a stretch begins hear, judged two bars on.
    pub offered: Vec<OfferedEvent<TonicizationReading>>,
}

#[derive(Serialize)]
pub struct TonicizationOutput {
    #[serde(flatten)]
    pub reading: TonicizationReading,
    /// Where the last chord of the stretch ends.
    pub end: f64,
    /// The indices of the first and the last span of the stretch.
    pub spans: (usize, usize),
    pub trace: Vec<Finding>,
    /// The first slice after which the reading held has this tonicization.
    pub heard: Option<PlaceOutput>,
}

/// A tonicization as one reading has it.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct TonicizationReading {
    /// Where the first chord of the stretch begins.
    pub start: f64,
    /// Where the last chord of the stretch begins. The stretch ends where that chord ends in the reading.
    pub last: f64,
    pub measure: String,
    /// The key around the stretch, which the listener keeps as the key.
    pub home: String,
    /// The key that the stretch turns toward.
    pub key: String,
    /// The Roman numeral of the tonicized key's tonic triad in the key around it, such as "V".
    pub degree: String,
    pub notation: NotationOutput,
}

/// How the reading writes the tonicization: with chords applied to the tonicized key while it stays in its own key,
/// or as a key area that it enters and leaves at once for the same key without confirming it.
#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum NotationOutput {
    AppliedChords,
    BriefKeyArea,
}

/// A tonicization that the reading held after some slice has.
#[derive(Serialize)]
pub struct HeldTonicizationOutput {
    #[serde(flatten)]
    pub reading: TonicizationReading,
    /// The runs of moments at which the reading held has the tonicization,
    /// each given by the indices of its first and last slice.
    pub moments: Vec<(usize, usize)>,
}

impl TonicizationReading {
    /// Reports whether two readings tonicize the same key within the same key from the same place.
    pub fn is_same_turn(&self, other: &TonicizationReading) -> bool {
        self.start == other.start && self.home == other.home && self.key == other.key
    }
}

/// Describes the tonicizations of the reading ranked first at the end, those of the reading held after each slice,
/// and those that the readings offered at each moment hear there.
pub fn tonicizations_output(context: &CadenceContext, offered: &[OfferedMoment]) -> TonicizationsOutput {
    let segments = settled_segments(context.analysis, context.slices);
    let chords = chords_of(&segments);
    let held = held_tonicizations(context);
    let top: Vec<TonicizationOutput> = tonicizations(&chords)
        .iter()
        .map(|tonicization| {
            let reading = tonicization_reading(&context.score.measures, &segments, tonicization);
            TonicizationOutput {
                heard: first_heard(context, &held, &reading),
                reading,
                end: segments[tonicization.last].end,
                spans: (tonicization.first, tonicization.last),
                trace: trace_tonicization(tonicization, &chords),
            }
        })
        .collect();
    let heard_there = |_: &OfferedMoment, reading: &HeardThere| reading.tonicizations.clone();
    let is_top = |turn: &TonicizationReading| top.iter().any(|other| other.reading.is_same_turn(turn));
    let offered = offered_events(offered, heard_there, is_top, TonicizationReading::is_same_turn);
    TonicizationsOutput { top, held, offered }
}

fn chords_of(segments: &[SegmentReading]) -> Vec<Label> {
    segments.iter().map(|segment| segment.label).collect()
}

pub(super) fn tonicization_reading(
    measures: &[Measure],
    segments: &[SegmentReading],
    tonicization: &Tonicization,
) -> TonicizationReading {
    let start = segments[tonicization.first].start;
    TonicizationReading {
        start,
        last: segments[tonicization.last].start,
        measure: measures[measure_at(measures, start)].number.clone(),
        home: tonicization.home.name(),
        key: tonicization.key.name(),
        degree: tonicization.degree(),
        notation: match tonicization.notation {
            Notation::AppliedChords => NotationOutput::AppliedChords,
            Notation::BriefKeyArea => NotationOutput::BriefKeyArea,
        },
    }
}

/// Lists every tonicization of the readings held after each slice, in time order
/// and then in order of the first moment at which it is held.
fn held_tonicizations(context: &CadenceContext) -> Vec<HeldTonicizationOutput> {
    let mut held: Vec<HeldTonicizationOutput> = Vec::new();
    for heard in Heard::moments(context.analysis, context.slices, 0.0) {
        let heard = heard.with_bars(&context.score.measures);
        let at = heard.now();
        for reading in tonicizations_held_after(&heard) {
            let known = held.iter().rposition(|other| other.reading == reading);
            let index = known.unwrap_or_else(|| {
                held.push(HeldTonicizationOutput { reading, moments: Vec::new() });
                held.len() - 1
            });
            extend_runs(&mut held[index].moments, at);
        }
    }
    held.sort_by(|a, b| a.reading.start.total_cmp(&b.reading.start).then(a.moments[0].cmp(&b.moments[0])));
    held
}

/// Returns the tonicizations of the reading held, placed in the bars heard.
fn tonicizations_held_after(heard: &Heard) -> Vec<TonicizationReading> {
    let measures = heard.bars();
    let segments = heard.held_reading();
    let found = tonicizations(&chords_of(&segments));
    found.iter().map(|tonicization| tonicization_reading(measures, &segments, tonicization)).collect()
}

/// Returns the first slice after which the reading held has a tonicization of the reading ranked first at the end.
fn first_heard(
    context: &CadenceContext,
    held: &[HeldTonicizationOutput],
    reading: &TonicizationReading,
) -> Option<PlaceOutput> {
    let same = held.iter().filter(|other| other.reading.is_same_turn(reading));
    let slice = same.map(|other| other.moments[0].0).min()?;
    Some(PlaceOutput {
        slice,
        time: context.slices[slice].start,
        measure: context.score.measures[context.slices[slice].measure].number.clone(),
    })
}
