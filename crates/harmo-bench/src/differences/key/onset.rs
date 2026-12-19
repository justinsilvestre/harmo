//! How soon the engine hears the analyst's new key where the analyst changes key:
//! when the new key is first offered by layer, when it first leads the beam,
//! and when the reading ranked first at the end first takes it, beside when a note of the new key
//! outside the old one is first heard.

use crate::differences::piece::context::PieceContext;
use crate::quantiles::{Quantiles, quantiles};
use crate::runner::EvalConfig;
use harmo::offers::layer::heard::layer_offers_at;
use harmo::score::frames::FRAME;
use harmo::theory::key::Key;
use serde::Serialize;
use std::collections::BTreeMap;

/// How far after the analyst's change of key the engine is followed, in quarter notes.
const HORIZON: f64 = 16.0;
/// Delays (in quarter notes) up to which shares are reported.
pub const WITHIN: [f64; 5] = [0.0, 1.0, 4.0, 8.0, 16.0];

/// The delays of one event after the analyst's changes of key, and how often each is reached in time.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DelayTally {
    pub onsets: u64,
    /// How many were reached within each of `WITHIN`.
    pub within: Vec<u64>,
    #[serde(skip)]
    pub delays: Vec<f64>,
    /// Among those reached within the horizon.
    pub delay: Option<Quantiles>,
}

impl DelayTally {
    fn add(&mut self, delay: Option<f64>) {
        self.within.resize(WITHIN.len(), 0);
        self.onsets += 1;
        for (count, limit) in self.within.iter_mut().zip(WITHIN) {
            *count += delay.is_some_and(|d| d <= limit) as u64;
        }
        self.delays.extend(delay);
    }

    fn merge(&mut self, other: &DelayTally) {
        self.within.resize(WITHIN.len(), 0);
        self.onsets += other.onsets;
        self.within.iter_mut().zip(&other.within).for_each(|(a, b)| *a += b);
        self.delays.extend_from_slice(&other.delays);
    }
}

/// Delays by group of onsets ("missed" where the reading ranked first at the end lacks the new key at the onset,
/// "taken" otherwise) and by event.
#[derive(Clone, Debug, Default, Serialize)]
pub struct OnsetTally {
    pub groups: BTreeMap<String, BTreeMap<String, DelayTally>>,
}

impl OnsetTally {
    pub fn merge(&mut self, other: &OnsetTally) {
        for (group, events) in &other.groups {
            let into = self.groups.entry(group.clone()).or_default();
            for (event, tally) in events {
                into.entry(event.clone()).or_default().merge(tally);
            }
        }
    }

    pub fn finish(&mut self) {
        for tally in self.groups.values_mut().flat_map(|events| events.values_mut()) {
            tally.delay = quantiles(&tally.delays);
        }
    }
}

pub fn tally_key_onsets(context: &PieceContext, config: &EvalConfig) -> OnsetTally {
    let main = context.main_frames();
    let mut tally = OnsetTally::default();
    for frame in 1..main.len() {
        let (Some(before), Some(after)) = (main[frame - 1], main[frame]) else {
            continue;
        };
        if before.key == after.key || context.is_disagreement(frame) {
            continue;
        }
        let is_missed = context.top[frame].is_none_or(|t| t.key != after.key);
        let group = tally.groups.entry(if is_missed { "missed" } else { "taken" }.into()).or_default();
        for (event, delay) in onset_delays(context, frame, (before.key, after.key), config) {
            group.entry(event.into()).or_default().add(delay);
        }
    }
    tally
}

/// The delay of each event after the onset at `frame` of the change from `keys.0` to `keys.1`.
fn onset_delays(
    context: &PieceContext,
    frame: usize,
    (old, new): (Key, Key),
    config: &EvalConfig,
) -> Vec<(&'static str, Option<f64>)> {
    let slices = &context.piece.slices;
    let onset = frame as f64 * FRAME;
    let area_end = area_end(context, frame, new);
    let limit = (onset + HORIZON).min(area_end);
    let first = context.frame_slices[frame];
    let span: Vec<usize> = (first..slices.len()).take_while(|&s| slices[s].start < limit).collect();
    let delay_of = |slice: Option<&usize>| slice.map(|&s| (slices[s].start - onset).max(0.0));
    let is_foreign =
        |s: &&usize| slices[**s].notes.iter().any(|n| new.is_scale_tone(n.tpc) && !old.is_scale_tone(n.tpc));
    let offered =
        |s: &&usize| layer_offers_at(&context.analysis, slices, **s, &config.offers).keys.contains(&new);
    let top_frames = frame..((limit / FRAME).ceil() as usize).min(context.top.len());
    let top = top_frames.clone().find(|&f| context.top[f].is_some_and(|t| t.key == new));
    vec![
        ("foreign note heard", delay_of(span.iter().find(is_foreign))),
        ("offered by layer", delay_of(span.iter().find(offered))),
        ("top reading", top.map(|f| (f - frame) as f64 * FRAME)),
    ]
}

/// The end time of the analyst's area in `key` that starts at `frame`.
fn area_end(context: &PieceContext, frame: usize, key: Key) -> f64 {
    let main = context.main_frames();
    let end = (frame..main.len()).find(|&f| main[f].is_some_and(|l| l.key != key)).unwrap_or(main.len());
    end as f64 * FRAME
}
