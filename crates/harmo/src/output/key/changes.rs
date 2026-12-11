//! The key changes of the analysis document: those of the reading ranked first at the end, each with its pivot chord
//! or the reason it has none, and those of the readings held after each slice.

pub mod held;

use crate::engine::path::{SegmentReading, settled_segments};
use crate::output::cadences::CadenceContext;
use crate::output::offered::events::{OfferedEvent, offered_events};
use crate::output::offered::moments::{HeardThere, OfferedMoment};
use crate::output::phrases::PlaceOutput;
use crate::readers::Finding;
use crate::readers::modulation::trace::{chord_name, figure_in, trace_key_change};
use crate::readers::modulation::{KeyChange, Passage, key_changes};
use crate::score::model::Measure;
use crate::score::slicing::measure_at;
use crate::theory::label::Label;
use held::{HeldKeyChangeOutput, first_heard, held_key_changes};
use serde::Serialize;

#[derive(Serialize)]
pub struct KeyChangesOutput {
    /// The key changes of the reading ranked first at the end, in time order.
    pub top: Vec<KeyChangeOutput>,
    /// Every key change that the reading held after some slice has, with the moments at which it is held.
    pub held: Vec<HeldKeyChangeOutput>,
    /// The key changes that the readings offered where a new key begins hear, judged two bars on.
    pub offered: Vec<OfferedEvent<KeyChangeReading>>,
}

#[derive(Serialize)]
pub struct KeyChangeOutput {
    #[serde(flatten)]
    pub change: KeyChangeReading,
    /// The index of the first span in the new key.
    pub span: usize,
    /// The index of the pivot chord's span.
    pub pivot_span: Option<usize>,
    pub trace: Vec<Finding>,
    /// The first slice after which the reading held has this key change:
    /// for a change with a pivot chord, the moment the listener first hears the chord as that pivot.
    pub heard: Option<PlaceOutput>,
}

/// A key change as one reading has it.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct KeyChangeReading {
    /// Where the reading's first chord in the new key begins.
    pub time: f64,
    pub measure: String,
    pub from: String,
    pub to: String,
    pub passage: PassageKind,
    pub pivot: Option<PivotOutput>,
}

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum PassageKind {
    Pivot,
    NoCommonChord,
    ChangeOfMode,
}

/// A pivot chord, with its Roman numeral in each key: the one its reading gives in the key
/// the reading has it in, and that of the same chord in the other key.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct PivotOutput {
    /// Where the chord begins.
    pub time: f64,
    pub measure: String,
    pub chord: String,
    pub from_figure: String,
    pub to_figure: String,
    /// The double label in textbook notation, such as "C: IV = G: I".
    pub label: String,
}

impl KeyChangeReading {
    /// Reports whether two readings' key changes are the same passage between the same keys:
    /// through the same pivot chord, or, without one, at the same place.
    pub fn is_same_passage(&self, other: &KeyChangeReading) -> bool {
        let is_same_place = self.pivot.is_some() || self.time == other.time;
        self.from == other.from && self.to == other.to && self.pivot == other.pivot && is_same_place
    }
}

/// Describes the key changes of the reading ranked first at the end, those of the reading held after each slice,
/// and those that the readings offered at each moment hear there.
pub fn key_changes_output(context: &CadenceContext, offered: &[OfferedMoment]) -> KeyChangesOutput {
    let segments = settled_segments(context.analysis, context.slices);
    let chords: Vec<Label> = segments.iter().map(|segment| segment.label).collect();
    let held = held_key_changes(context);
    let top: Vec<KeyChangeOutput> = key_changes(&chords)
        .iter()
        .map(|change| {
            let reading = key_change_reading(&context.score.measures, &segments, change);
            KeyChangeOutput {
                heard: first_heard(context, &held, &reading),
                change: reading,
                span: change.at,
                pivot_span: change.pivot(),
                trace: trace_key_change(change, &chords),
            }
        })
        .collect();
    let heard_there = |_: &OfferedMoment, reading: &HeardThere| reading.key_changes.clone();
    let is_top = |change: &KeyChangeReading| top.iter().any(|other| other.change.is_same_passage(change));
    let offered = offered_events(offered, heard_there, is_top, |a, b| a == b);
    KeyChangesOutput { top, held, offered }
}

/// Lists the key changes of a reading, given as its segments.
pub(crate) fn key_change_readings(
    measures: &[Measure],
    segments: &[SegmentReading],
) -> Vec<KeyChangeReading> {
    let chords: Vec<Label> = segments.iter().map(|segment| segment.label).collect();
    key_changes(&chords).iter().map(|change| key_change_reading(measures, segments, change)).collect()
}

pub(crate) fn key_change_reading(
    measures: &[Measure],
    segments: &[SegmentReading],
    change: &KeyChange,
) -> KeyChangeReading {
    let time = segments[change.at].start;
    KeyChangeReading {
        time,
        measure: measure_of(measures, time),
        from: change.from.name(),
        to: change.to.name(),
        passage: match change.passage {
            Passage::Pivot(_) => PassageKind::Pivot,
            Passage::NoCommonChord => PassageKind::NoCommonChord,
            Passage::ChangeOfMode => PassageKind::ChangeOfMode,
        },
        pivot: change.pivot().map(|chord| pivot_output(measures, &segments[chord], change)),
    }
}

fn pivot_output(measures: &[Measure], segment: &SegmentReading, change: &KeyChange) -> PivotOutput {
    let (from_figure, to_figure) =
        (figure_in(&segment.label, change.from), figure_in(&segment.label, change.to));
    PivotOutput {
        time: segment.start,
        measure: measure_of(measures, segment.start),
        chord: chord_name(&segment.label),
        label: format!("{}: {from_figure} = {}: {to_figure}", change.from.name(), change.to.name()),
        from_figure,
        to_figure,
    }
}

fn measure_of(measures: &[Measure], time: f64) -> String {
    measures[measure_at(measures, time)].number.clone()
}
