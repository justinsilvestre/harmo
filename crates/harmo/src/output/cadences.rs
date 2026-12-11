//! The cadences of the analysis document: those of the reading ranked first at the end, with the chords that make them,
//! their traces and the cadence readings that other hypotheses of the beam imply for the same arrival,
//! and the cadences that later music revised.

pub mod alternatives;
pub mod held;
pub mod offers;

use super::analysis::Status;
use super::offered::events::{OfferedEvent, offered_events};
use super::offered::moments::{HeardThere, OfferedMoment};
use crate::engine::model::KeySegment;
use crate::engine::search::Analysis;
use crate::offers::config::OfferConfig;
use crate::pitch::tpc_name;
use crate::readers::Finding;
use crate::readers::cadence::Cadence;
use crate::readers::cadence::judgment::{Judgment, Role};
use crate::readers::cadence::reader::{cadences_now, judgments_top};
use crate::readers::cadence::trace::trace_cadences;
use crate::score::model::Score;
use crate::score::slicing::{Slice, measure_at};
use alternatives::{CadenceReading, Ranked};
use held::{HeldCadenceOutput, held_cadences};
use offers::rank_cadence;
use serde::Serialize;

#[derive(Serialize)]
pub struct CadencesOutput {
    /// The cadences of the reading ranked first at the end, in time order.
    pub top: Vec<CadenceOutput>,
    /// Cadences that the readings at the time heard but the reading ranked first at the end does not: revised away.
    pub only_held_at_moment: Vec<CadencePlaceOutput>,
    /// Cadences of the reading ranked first at the end that the readings at the time did not hear: revised in.
    pub only_in_top: Vec<CadencePlaceOutput>,
    /// Every cadence that the reading held after some slice has, with the moments at which it is held.
    pub held: Vec<HeldCadenceOutput>,
    /// The cadences that the readings offered at an arrival hear, judged two bars on.
    pub offered: Vec<OfferedEvent<CadencePlaceOutput>>,
}

#[derive(Serialize)]
pub struct CadenceOutput {
    #[serde(flatten)]
    pub place: CadencePlaceOutput,
    /// Interpretive when its own key reading may make another cadence, or another hypothesis's cadence
    /// reading of the arrival lies within the interpretive margin.
    pub status: Status,
    /// The chords the detector read, earliest first, ending with the arrival.
    pub chords: Vec<CadenceChordOutput>,
    pub trace: Vec<Finding>,
    /// How far the best hypothesis of the beam implying this cadence falls below the beam's best,
    /// or `None` when no hypothesis within the key margin implies it.
    pub score_gap: Option<f32>,
    /// The other cadence readings of the arrival, best first: those its own key reading may make, then
    /// those the beam's other hypotheses imply. A `cadence` of `None` is no cadence.
    pub alternatives: Vec<Ranked>,
}

/// A cadence and where it arrives.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct CadencePlaceOutput {
    #[serde(flatten)]
    pub cadence: CadenceReading,
    pub slice: usize,
    pub time: f64,
    pub measure: String,
}

#[derive(Serialize)]
pub struct CadenceChordOutput {
    pub role: Role,
    pub time: f64,
    pub chord: String,
    pub figure: String,
    pub key: String,
}

/// What describing the cadences of an analysis needs.
pub struct CadenceContext<'a> {
    pub score: &'a Score,
    pub slices: &'a [Slice],
    pub analysis: &'a Analysis,
    pub config: &'a OfferConfig,
}

/// Describes the cadences of the reading ranked first at the end, those that later music revised,
/// those held after each slice, given as `held_by_slice`, and those that the readings offered at each moment hear there.
pub fn cadences_output(
    context: &CadenceContext,
    held_by_slice: &[Vec<Cadence>],
    offered: &[OfferedMoment],
) -> CadencesOutput {
    let (analysis, slices, lag) = (context.analysis, context.slices, context.config.offer_lag);
    let judgments = judgments_top(analysis, slices, lag);
    let traces = trace_cadences(&judgments, slices);
    let top: Vec<Cadence> = judgments.iter().map(Judgment::cadence).collect();
    let now = cadences_now(analysis, slices, lag);
    let missing_from = |cadences: &[Cadence], from: &[Cadence]| -> Vec<CadencePlaceOutput> {
        cadences.iter().filter(|c| !from.contains(c)).map(|c| place(context, c)).collect()
    };
    let top_places: Vec<CadencePlaceOutput> = top.iter().map(|c| place(context, c)).collect();
    let heard_there = |_: &OfferedMoment, reading: &HeardThere| reading.cadences.clone();
    let is_top = |cadence: &CadencePlaceOutput| top_places.contains(cadence);
    CadencesOutput {
        offered: offered_events(offered, heard_there, is_top, |a, b| a == b),
        top: judgments.iter().zip(traces).map(|(j, trace)| cadence_output(context, j, trace)).collect(),
        only_held_at_moment: missing_from(&now, &top),
        only_in_top: missing_from(&top, &now),
        held: held_cadences(context, held_by_slice),
    }
}

fn cadence_output(context: &CadenceContext, judgment: &Judgment, trace: Vec<Finding>) -> CadenceOutput {
    let cadence = judgment.cadence();
    let ranked = rank_cadence(context.analysis, context.slices, context.config, judgment);
    let is_close = |a: &Ranked| a.within_reading || a.score_gap <= context.config.interpretive_margin;
    let is_open = ranked.alternatives.iter().any(is_close);
    CadenceOutput {
        place: place(context, &cadence),
        status: if is_open { Status::Interpretive } else { Status::Determined },
        chords: judgment
            .chords
            .iter()
            .map(|chord| chord_output(&chord.segment, chord.role, context))
            .collect(),
        trace,
        score_gap: ranked.own_gap,
        alternatives: ranked.alternatives,
    }
}

fn chord_output(segment: &KeySegment, role: Role, context: &CadenceContext) -> CadenceChordOutput {
    let label = segment.label();
    CadenceChordOutput {
        role,
        time: context.slices[segment.heard.start as usize].start,
        chord: format!("{}{}", tpc_name(segment.heard.chord.root), segment.heard.chord.quality.label()),
        figure: label.figure(),
        key: label.key.name(),
    }
}

pub(super) fn place(context: &CadenceContext, cadence: &Cadence) -> CadencePlaceOutput {
    let time = context.slices[cadence.slice].start;
    let measures = &context.score.measures;
    CadencePlaceOutput {
        cadence: CadenceReading::of(cadence),
        slice: cadence.slice,
        time,
        measure: measures[measure_at(measures, time)].number.clone(),
    }
}
