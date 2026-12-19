//! The phrase endings of the analysis document: those of the reading ranked first at the end, the endings that later
//! music revised, and the endings held after each slice.
//!
//! Every ending comes from the conditions of `readers::phrase::conditions`, which weigh nothing
//! (docs/design/listener-state.md, "What the model leaves to score"): "the reading ranked first" and "the reading
//! held" are the first in the order the states keep, which names no preference; no other placement is listed and no
//! rule weighs an ending; an ending is heard at the time once settled, as the readings offered are; and once heard,
//! it is held from then on, since a phrase's completeness "cannot be revoked by the addition of new material"
//! (Rothstein, p. 96).

use super::analysis::Status;
use super::cadences::CadenceContext;
use super::cadences::alternatives::CadenceReading;
use super::offered::events::{OfferedEvent, offered_events};
use super::offered::moments::{HeardThere, OfferedMoment};
use crate::heard::Heard;
use crate::readers::cadence::reader::cadences_top;
use crate::readers::phrase::Finding;
use crate::readers::phrase::conditions;
use crate::score::model::Score;
use crate::score::slicing::{Slice, measure_at};
use serde::Serialize;

#[derive(Serialize)]
pub struct PhrasesOutput {
    /// The phrase endings of the reading ranked first at the end, in time order.
    pub top: Vec<PhraseEndingOutput>,
    /// Endings that the readings at the time heard but the reading ranked first at the end does not: revised away.
    pub only_held_at_moment: Vec<PlaceOutput>,
    /// Endings of the reading ranked first at the end that the readings at the time did not hear: revised in.
    pub only_in_top: Vec<PlaceOutput>,
    /// Every ending that the division held after some slice has, with the moments at which it is held.
    pub held: Vec<HeldEndingOutput>,
    /// The endings that the readings offered at a place hear, judged two bars on.
    pub offered: Vec<OfferedEvent<PlaceOutput>>,
}

#[derive(Serialize)]
pub struct PhraseEndingOutput {
    #[serde(flatten)]
    pub place: PlaceOutput,
    /// Determined: no other placement of the ending is weighed against it.
    pub status: Status,
    /// The cadence of the reading ranked first at the end that arrives on the ending, if one does, as `cadences` gives it.
    pub cadence: Option<CadenceReading>,
    /// The rules that weighed the ending: none.
    pub trace: Vec<Finding>,
    /// The other placements of the ending: none.
    pub alternatives: Vec<AlternativeOutput>,
}

/// Where a phrase ending falls: the slice on which its last note or chord begins.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct PlaceOutput {
    pub slice: usize,
    pub time: f64,
    pub measure: String,
}

/// A phrase ending that the division held after some slice has.
#[derive(Serialize)]
pub struct HeldEndingOutput {
    #[serde(flatten)]
    pub place: PlaceOutput,
    /// The runs of moments at which the division held has the ending,
    /// each given by the indices of its first and last slice.
    pub moments: Vec<(usize, usize)>,
}

#[derive(Serialize)]
pub struct AlternativeOutput {
    /// The other ending, or `None` for no ending between the neighboring ones.
    pub place: Option<PlaceOutput>,
    pub score_gap: f32,
}

/// Describes the phrase endings of the reading ranked first at the end, those that later music revised, those held
/// after each slice, and those that the readings offered at each moment hear there.
pub fn phrases_output(context: &CadenceContext, offered: &[OfferedMoment]) -> PhrasesOutput {
    let _unscored = crate::engine::unscored::forbid(true);
    let CadenceContext { score, slices, analysis, config } = *context;
    let place = |slice: usize| place(score, slices, slice);
    let cadences = cadences_top(analysis, slices, config.offer_lag);
    let top = conditions::ending_slices_top(analysis, slices, config.offer_lag);
    let now =
        conditions::ending_slices_now(Heard::moments(analysis, slices, config.settled_lag), config.offer_lag);
    let missing_from = |endings: &[usize], from: &[usize]| -> Vec<PlaceOutput> {
        endings.iter().filter(|slice| !from.contains(slice)).map(|&slice| place(slice)).collect()
    };
    let ending = |&slice: &usize| PhraseEndingOutput {
        place: place(slice),
        status: Status::Determined,
        cadence: cadences.iter().find(|c| c.slice == slice).map(CadenceReading::of),
        trace: vec![],
        alternatives: vec![],
    };
    let heard_there = |moment: &OfferedMoment, reading: &HeardThere| {
        if reading.ends_phrase { vec![moment.at.clone()] } else { vec![] }
    };
    let is_top = |place: &PlaceOutput| top.contains(&place.slice);
    let last = slices.len() - 1;
    let judged_at = |slice: usize| {
        let heard = Heard::at(analysis, slices, slice, config.settled_lag);
        heard.last().min(last)
    };
    PhrasesOutput {
        offered: offered_events(offered, heard_there, is_top, |a, b| a == b),
        top: top.iter().map(ending).collect(),
        only_held_at_moment: missing_from(&now, &top),
        only_in_top: missing_from(&top, &now),
        held: now
            .iter()
            .map(|&slice| HeldEndingOutput { place: place(slice), moments: vec![(judged_at(slice), last)] })
            .collect(),
    }
}

pub(super) fn place(score: &Score, slices: &[Slice], slice: usize) -> PlaceOutput {
    let time = slices[slice].start;
    let measures = &score.measures;
    PlaceOutput { slice, time, measure: measures[measure_at(measures, time)].number.clone() }
}
