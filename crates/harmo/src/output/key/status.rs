//! The key status of a span's first slice: whether its key is settled or open between rival keys,
//! read from the beam that offers the span's readings, with the rules that favour each key.

use crate::engine::model::Category;
use crate::engine::model::KeyHypothesisId;
use crate::engine::trace::difference::RuleDifference;
use crate::offers::key_status::states::key_status_by_states;
use crate::offers::key_status::{KeyRival, KeyRivalry, key_rivalry, key_status_at, label_rivalry};
use crate::output::analysis::{ReadingOutput, reading_output};
use crate::output::offers::OfferContext;
use crate::score::slicing::measure_at;
use crate::theory::label::Label;
use serde::Serialize;

/// Whether the key of a slice is settled or open, from the beam a short time after it.
#[derive(Serialize)]
pub struct KeyStatusOutput {
    /// Whether the best hypothesis holding another key lies within the interpretive margin of the best; in the
    /// search that holds a listener state, whether the readings offered hold more than one key.
    pub open: bool,
    /// The key of the best hypothesis of the beam.
    pub leading_key: String,
    /// The best hypothesis's reading of the slice.
    /// It can differ from the span's `reading`, which comes from the hypothesis ranked first at the end traced back.
    pub leading_reading: ReadingOutput,
    /// The best hypothesis holding another key, when it lies within the key offer margin of the best; in the
    /// search that holds a listener state, the first reading offered in another key.
    pub rival: Option<RivalKeyOutput>,
}

/// The best hypothesis of the beam that reads the slice in another key than the leading one.
#[derive(Serialize)]
pub struct RivalKeyOutput {
    pub key: String,
    /// The rival's reading of the slice.
    pub reading: ReadingOutput,
    /// The leader's score minus the rival's.
    pub score_gap: f32,
    /// How the leader's and the rival's readings of the slice relate.
    pub rivalry: KeyRivalry,
    /// Where the two hypotheses' readings part, in quarter notes, and the measure there.
    pub parted: Option<f64>,
    pub parted_measure: Option<String>,
    /// Each rule's share of the score gap since the two parted, largest first:
    /// positive when the rule favours the leader, negative when it favours the rival.
    pub evidence: Vec<RuleDifference>,
}

/// Returns the key status of the context's slice, or `None` when the beam holds no reading of it.
pub fn key_status_output(context: &OfferContext) -> Option<KeyStatusOutput> {
    let status = match context.heard.merged().at_every_slice {
        true => key_status_by_states(context.heard, context.config)?,
        false => key_status_at(context.heard)?,
    };
    let leading_reading = held_reading(context, status.leader);
    let is_near =
        |rival: &KeyRival| status.open_by_states.is_some() || rival.gap <= context.config.key_offer_margin;
    let rival = status.rival.filter(is_near);
    Some(KeyStatusOutput {
        open: status.is_open(context.config.interpretive_margin),
        leading_key: leading_reading.key.clone(),
        leading_reading,
        rival: rival.map(|rival| rival_output(context, status.leader, rival)),
    })
}

fn rival_output(context: &OfferContext, leader: KeyHypothesisId, rival: KeyRival) -> RivalKeyOutput {
    let heard = context.heard;
    let segment =
        |hypothesis| heard.segment_at(hypothesis, heard.now()).expect("a ranked hypothesis reads the slice");
    let (evidence, parted) = heard.trace_difference(context.rules, (leader, rival.hypothesis));
    let measures = &context.history.score.measures;
    let (reading, rivalry) = match rival.reading {
        Some(label) => {
            let leading = segment(leader).label();
            (offered_reading(context, rival.hypothesis, &label), label_rivalry(&leading, &label))
        }
        None => (
            held_reading(context, rival.hypothesis),
            key_rivalry(&segment(leader), &segment(rival.hypothesis)),
        ),
    };
    RivalKeyOutput {
        key: reading.key.clone(),
        reading,
        score_gap: rival.gap,
        rivalry,
        parted,
        parted_measure: parted.map(|time| measures[measure_at(measures, time)].number.clone()),
        evidence,
    }
}

fn held_reading(context: &OfferContext, hypothesis: KeyHypothesisId) -> ReadingOutput {
    let heard = context.heard;
    let segment =
        heard.segment_covering(hypothesis, heard.now()).expect("a ranked hypothesis covers the slice");
    reading_output(&segment.label, segment.reading.function.category)
}

/// Describes a reading offered from `hypothesis`, which may name another key than the hypothesis holds: such a
/// reading names its chord as applied where it tonicizes a key, and as diatonic otherwise.
fn offered_reading(context: &OfferContext, hypothesis: KeyHypothesisId, label: &Label) -> ReadingOutput {
    let heard = context.heard;
    let segment =
        heard.segment_covering(hypothesis, heard.now()).expect("an offering hypothesis covers the slice");
    let category = match (segment.label == *label, label.tonicized) {
        (true, _) => segment.reading.function.category,
        (false, Some(_)) => Category::Applied,
        (false, None) => Category::Diatonic,
    };
    reading_output(label, category)
}
