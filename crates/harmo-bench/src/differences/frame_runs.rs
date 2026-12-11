//! Frame-sequence tests: shifted chord changes, runs of identical labels and runs of wrong keys.

use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;

/// Reports whether the engine's label at `frame` is wrong only because a chord change is shifted
/// by at most `reach` frames: the expert's label changes within `reach` frames on one side,
/// and the engine shows the expert's label within `reach` frames on the other.
pub fn is_shifted(expert: &[Option<Label>], engine: &[Option<Label>], frame: usize, reach: usize) -> bool {
    let Some(label) = &expert[frame] else {
        return false;
    };
    let matches_at = |f: usize| engine.get(f).copied().flatten().is_some_and(|e| is_exact_match(&e, label));
    let (start, end) = run_bounds(expert, frame);
    let is_late = frame - start < reach && (1..=reach).any(|d| matches_at(frame + d));
    let is_early = end - frame <= reach && (1..=reach.min(frame)).any(|d| matches_at(frame - d));
    is_late || is_early
}

/// Returns the first frame and one past the last frame of the run of equal labels around `frame`.
pub fn run_bounds(frames: &[Option<Label>], frame: usize) -> (usize, usize) {
    let same = |f: usize| is_same(&frames[f], &frames[frame]);
    let start = (0..frame).rev().find(|&f| !same(f)).map_or(0, |f| f + 1);
    let end = (frame + 1..frames.len()).find(|&f| !same(f)).unwrap_or(frames.len());
    (start, end)
}

/// Returns, for each frame, the length in frames of the run of consecutive frames over
/// which the expert's and the engine's keys stay the same pair.
/// Frames with a missing label count as their own pair.
pub fn key_run_lengths(expert: &[Option<Label>], engine: &[Option<Label>]) -> Vec<usize> {
    let pair = |f: usize| (expert[f].map(|l| l.key), engine.get(f).copied().flatten().map(|l| l.key));
    let mut lengths = vec![0; expert.len()];
    let mut start = 0;
    for frame in 1..=expert.len() {
        if frame == expert.len() || pair(frame) != pair(start) {
            lengths[start..frame].fill(frame - start);
            start = frame;
        }
    }
    lengths
}

/// Counts the chord changes in a frame sequence, skipping frames without a label.
pub fn count_changes(frames: impl Iterator<Item = Option<Label>>) -> u64 {
    let labels: Vec<Label> = frames.flatten().collect();
    labels.windows(2).filter(|pair| !is_exact_match(&pair[0], &pair[1])).count() as u64
}

fn is_same(a: &Option<Label>, b: &Option<Label>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => is_exact_match(a, b),
        (None, None) => true,
        _ => false,
    }
}
