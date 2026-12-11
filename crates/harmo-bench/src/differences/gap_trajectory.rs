//! How the best hypothesis holding the analyst's key for a wrong frame
//! fares against the first-ranked reading's own hypothesis as the music goes on.

use super::piece::context::PieceContext;
use crate::quantiles::{Quantiles, quantiles};
use harmo::engine::model::KeyHypothesisId;
use serde::Serialize;

/// Quarter notes after the frame's slice at which the gap is read.
pub const OFFSETS: [f64; 7] = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

/// For each of `OFFSETS`: how many frames still had a descendant in the beam,
/// and the gap of the best one below the first-ranked reading's hypothesis there.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Trajectory {
    pub frames: u64,
    /// Frames whose key the best hypothesis two quarter notes later reads as the analyst does.
    pub now_right: u64,
    pub alive: Vec<u64>,
    #[serde(skip)]
    pub samples: Vec<Vec<f64>>,
    pub gaps: Vec<Option<Quantiles>>,
}

impl Trajectory {
    pub fn add(&mut self, gaps: &[Option<f64>], frames: u64) {
        self.alive.resize(OFFSETS.len(), 0);
        self.samples.resize(OFFSETS.len(), Vec::new());
        self.frames += frames;
        for (index, gap) in gaps.iter().enumerate() {
            if let Some(gap) = gap {
                self.alive[index] += frames;
                self.samples[index].extend(std::iter::repeat_n(*gap, frames as usize));
            }
        }
    }

    pub fn merge(&mut self, other: &Trajectory) {
        self.alive.resize(OFFSETS.len(), 0);
        self.samples.resize(OFFSETS.len(), Vec::new());
        self.frames += other.frames;
        self.now_right += other.now_right;
        for (index, alive) in other.alive.iter().enumerate() {
            self.alive[index] += alive;
            self.samples[index].extend_from_slice(&other.samples[index]);
        }
    }

    pub fn finish(&mut self) {
        self.gaps = self.samples.iter().map(|s| quantiles(s)).collect();
    }
}

/// Follows the descendants of `held`, stored at `slice`, and returns the gap of the best of them
/// below the first-ranked reading's hypothesis at each of `OFFSETS`, or `None` once none is left.
pub fn follow(
    context: &PieceContext,
    top: &[KeyHypothesisId],
    slice: usize,
    mut held: Vec<KeyHypothesisId>,
) -> Vec<Option<f64>> {
    let (layers, slices) = (&context.analysis.layers, &context.piece.slices);
    let start = slices[slice].start;
    let mut gaps = Vec::with_capacity(OFFSETS.len());
    let mut at = slice;
    for offset in OFFSETS {
        while at + 1 < slices.len() && slices[at + 1].start <= start + offset && !held.is_empty() {
            at += 1;
            let beam = layers.key.ranking(at).map(|r| r.iter().collect::<Vec<_>>()).unwrap_or_default();
            held = beam.into_iter().filter(|h| held.contains(&layers.key.get(*h).parent)).collect();
        }
        let best = held.iter().map(|&h| layers.score(h)).fold(f32::NEG_INFINITY, f32::max);
        gaps.push(top.get(at).filter(|_| !held.is_empty()).map(|&t| (layers.score(t) - best) as f64));
    }
    gaps
}
