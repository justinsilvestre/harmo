//! Tallies what later listening corrects and what it spoils: frames by whether the reading held at
//! the moment (the reading ranked first at the time) and the reading ranked first at the end are right, counting as right
//! first the expert's own label and then also a label written differently,
//! with the spoiled frames split by the first-ranked reading's error and the corrected ones by the moment's.
//! It is report-only: no check uses it.

use super::flow_shape::{NeighbourKeys, shape_of};
use super::frame_runs::key_run_lengths;
use super::piece::context::PieceContext;
use super::piece::errors::classify_reading;
use crate::equivalence::detail::JudgedReading;
use crate::runner::{EvalConfig, now_frames};
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;
use serde::Serialize;
use std::collections::BTreeMap;

/// Frames by flow: right in both readings, corrected (wrong at the moment, right at the end),
/// spoiled (right at the moment, wrong at the end) and wrong in both.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Flows {
    pub both_right: u64,
    pub corrected: u64,
    pub spoiled: u64,
    pub both_wrong: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct FlowTally {
    pub right: Flows,
    pub written_differently: Flows,
    /// Spoiled frames, counting only the expert's own label as right, by the error kind of the reading ranked first at the end.
    pub spoiled_kinds: BTreeMap<String, u64>,
    /// Corrected frames, counting only the expert's own label as right, by the error kind of the reading held at the moment.
    pub corrected_kinds: BTreeMap<String, u64>,
    /// Spoiled frames, counting only the expert's own label as right, by how the reading ranked first at the end differs (see `flow_shape`).
    pub spoiled_shapes: BTreeMap<String, u64>,
    /// Corrected frames, counting only the expert's own label as right, by how the reading held at the moment differs.
    pub corrected_shapes: BTreeMap<String, u64>,
}

impl Flows {
    fn add(&mut self, (top, now): (bool, bool)) {
        *match (top, now) {
            (true, true) => &mut self.both_right,
            (true, false) => &mut self.corrected,
            (false, true) => &mut self.spoiled,
            (false, false) => &mut self.both_wrong,
        } += 1;
    }

    fn merge(&mut self, other: &Flows) {
        self.both_right += other.both_right;
        self.corrected += other.corrected;
        self.spoiled += other.spoiled;
        self.both_wrong += other.both_wrong;
    }
}

impl FlowTally {
    pub fn merge(&mut self, other: &FlowTally) {
        self.right.merge(&other.right);
        self.written_differently.merge(&other.written_differently);
        for (mine, theirs) in [
            (&mut self.spoiled_kinds, &other.spoiled_kinds),
            (&mut self.corrected_kinds, &other.corrected_kinds),
            (&mut self.spoiled_shapes, &other.spoiled_shapes),
            (&mut self.corrected_shapes, &other.corrected_shapes),
        ] {
            theirs.iter().for_each(|(name, frames)| *mine.entry(name.clone()).or_default() += frames);
        }
    }
}

pub fn tally_flows(context: &PieceContext, config: &EvalConfig) -> FlowTally {
    let main = context.main_frames();
    let now = now_frames(&context.analysis, context.piece, main.len(), config);
    let now_runs = key_run_lengths(main, &now);
    let neighbours = NeighbourKeys::new(main);
    let view = context.piece.expert_view(0, context.judging);
    let (top_reading, now_reading) = (JudgedReading::new(&context.top), JudgedReading::new(&now));
    let mut tally = FlowTally::default();
    for (frame, expert) in main.iter().enumerate() {
        let Some(expert) = expert else { continue };
        let is_right = |labels: &[Option<Label>]| labels[frame].is_some_and(|l| is_exact_match(&l, expert));
        let flow = (is_right(&context.top), is_right(&now));
        let credited = |reading: &JudgedReading| view.credit_in(reading, frame).is_some();
        tally.right.add(flow);
        tally.written_differently.add((credited(&top_reading), credited(&now_reading)));
        let (wrong, runs, kinds, shapes) = match flow {
            (false, true) => {
                (&context.top, &context.key_runs, &mut tally.spoiled_kinds, &mut tally.spoiled_shapes)
            }
            (true, false) => (&now, &now_runs, &mut tally.corrected_kinds, &mut tally.corrected_shapes),
            _ => continue,
        };
        let engine = wrong[frame].as_ref();
        let kind = classify_reading(context, (wrong, runs), frame, (expert, engine));
        *kinds.entry(kind.name()).or_default() += 1;
        *shapes.entry(shape_of(expert, engine, &neighbours, frame).to_string()).or_default() += 1;
    }
    tally
}
