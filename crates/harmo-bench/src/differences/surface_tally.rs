//! Tallies the surface split of a piece for the differences report: accuracy and agreement by class,
//! error kinds by class, and the longest root errors where the notes do not spell the chord
//! but the analysts agree on its root.

use super::error_kind::ErrorKind;
use super::piece::context::PieceContext;
use super::piece::errors::describe;
use crate::surface::counts::{SurfaceCounts, count_surface};
use crate::surface::fit::SurfaceClass;
use crate::surface::split::{frame_times, sounding_notes};
use harmo::pitch::tpc_name;
use harmo::theory::label::Label;
use serde::Serialize;
use std::collections::BTreeMap;

/// How many runs each set keeps.
pub const RUN_LIMIT: usize = 40;

#[derive(Clone, Debug, Default, Serialize)]
pub struct SurfaceTally {
    pub counts: SurfaceCounts,
    /// Frames of each error kind in the clear class and in the hard class.
    pub kinds: BTreeMap<String, [u64; 2]>,
    /// The longest runs of hard frames where both analysts agree on the root and the reading ranked first at the end
    /// has another, longest first.
    pub runs: Vec<HardRun>,
}

/// A run of consecutive hard frames with the same two analysts' labels and the root wrong.
#[derive(Clone, Debug, Serialize)]
pub struct HardRun {
    pub piece: String,
    pub measures: String,
    pub frames: u64,
    pub main: String,
    pub second: String,
    /// The first-ranked reading's labels over the run, most frames first.
    pub engine: String,
    /// The spelled pitches sounding over the run, with their summed durations in quarter notes.
    pub sounding: String,
}

impl SurfaceTally {
    pub fn merge(&mut self, other: &SurfaceTally) {
        self.counts.merge(&other.counts);
        for (kind, frames) in &other.kinds {
            let mine = self.kinds.entry(kind.clone()).or_default();
            mine.iter_mut().zip(frames).for_each(|(m, f)| *m += f);
        }
        self.runs.extend_from_slice(&other.runs);
        self.runs.sort_by_key(|r| std::cmp::Reverse(r.frames));
        self.runs.truncate(RUN_LIMIT);
    }
}

pub fn tally_surface(context: &PieceContext, kinds: &[Option<ErrorKind>]) -> SurfaceTally {
    let piece = context.piece;
    let mut tally = SurfaceTally {
        counts: count_surface(&piece.surface, &context.top, piece.analysis_frames()),
        runs: hard_runs(context),
        ..SurfaceTally::default()
    };
    for (class, kind) in piece.surface.iter().zip(kinds) {
        let column = match class {
            Some(SurfaceClass::Clear) => 0,
            Some(SurfaceClass::Hard(_)) => 1,
            _ => continue,
        };
        if let Some(kind) = kind {
            tally.kinds.entry(kind.name()).or_default()[column] += 1;
        }
    }
    tally
}

/// Finds the runs of hard frames where the analysts agree on the root and the reading ranked first at the end does not.
fn hard_runs(context: &PieceContext) -> Vec<HardRun> {
    let (main, Some(second)) = context.piece.analysis_frames() else {
        return Vec::new();
    };
    let is_counted = |frame: usize| -> Option<(Label, Label)> {
        let (a, b) = (main[frame]?, second[frame]?);
        let is_hard = matches!(context.piece.surface[frame], Some(SurfaceClass::Hard(_)));
        let is_wrong = context.top[frame].is_none_or(|t| t.root != a.root);
        (is_hard && a.root == b.root && is_wrong).then_some((a, b))
    };
    let mut runs: Vec<HardRun> = Vec::new();
    let mut start = 0;
    while start < main.len() {
        let Some(labels) = is_counted(start) else {
            start += 1;
            continue;
        };
        let end = (start..main.len()).find(|&f| is_counted(f) != Some(labels)).unwrap_or(main.len());
        runs.push(describe_run(context, (start, end), labels));
        start = end;
    }
    runs.sort_by_key(|r| std::cmp::Reverse(r.frames));
    runs.truncate(RUN_LIMIT);
    runs
}

fn describe_run(
    context: &PieceContext,
    (start, end): (usize, usize),
    (main, second): (Label, Label),
) -> HardRun {
    let mut sounding = sounding_notes(&context.piece.slices, frame_times(start, end));
    sounding.sort_by(|a, b| b.1.total_cmp(&a.1));
    let pitches: Vec<String> = sounding.iter().map(|(tpc, q)| format!("{} {q:.1}", tpc_name(*tpc))).collect();
    let measures = (context.measure_of(start), context.measure_of(end - 1));
    HardRun {
        piece: context.piece.id.clone(),
        measures: if measures.0 == measures.1 {
            measures.0
        } else {
            format!("{}-{}", measures.0, measures.1)
        },
        frames: (end - start) as u64,
        main: describe(Some(&main)),
        second: describe(Some(&second)),
        engine: engine_labels(&context.top[start..end]),
        sounding: pitches.join(", "),
    }
}

/// Names the distinct labels of the reading ranked first at the end over a run, most frames first.
fn engine_labels(top: &[Option<Label>]) -> String {
    let mut frames: Vec<(String, usize)> = Vec::new();
    for label in top {
        let name = describe(label.as_ref());
        match frames.iter_mut().find(|(n, _)| *n == name) {
            Some((_, count)) => *count += 1,
            None => frames.push((name, 1)),
        }
    }
    frames.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    frames.iter().map(|(name, count)| format!("{name} ({count})")).collect::<Vec<_>>().join(", ")
}
