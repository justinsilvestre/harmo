//! Samples labels on a fixed time grid, as AugmentedNet does when it evaluates.

use crate::score::model::Offset;
use crate::score::slicing::Slice;
use crate::theory::label::Label;
use crate::theory::label::matching::is_exact_match;

/// AugmentedNet evaluates on a grid of thirty-second notes.
pub const FRAME: Offset = 0.125;

/// Returns the label in force at each frame, given labels sorted by start time.
pub fn frame_labels(labels: &[(Offset, Option<Label>)], end: Offset) -> Vec<Option<Label>> {
    let count = (end / FRAME).ceil() as usize;
    let mut frames = Vec::with_capacity(count);
    let mut next = 0;
    let mut current = None;
    for index in 0..count {
        let time = index as f64 * FRAME + 1e-6;
        while next < labels.len() && labels[next].0 <= time {
            current = Some(labels[next].1);
            next += 1;
        }
        frames.push(current.flatten());
    }
    frames
}

/// Returns, for each of `count` frames, the index of the slice sounding at that frame.
pub fn frame_slices(slices: &[Slice], count: usize) -> Vec<usize> {
    let mut slice = 0;
    let mut slice_at = |frame: usize| {
        let time = frame as f64 * FRAME + 1e-6;
        while slice + 1 < slices.len() && slices[slice + 1].start <= time {
            slice += 1;
        }
        slice
    };
    (0..count).map(&mut slice_at).collect()
}

/// Splits the frames into runs of equal labels, as (first frame, one past the last frame).
pub fn label_runs(frames: &[Option<Label>]) -> Vec<(usize, usize)> {
    label_runs_by(frames, is_exact_match)
}

/// The runs of equal labels of a sequence of frames, with the run each frame lies in.
pub struct LabelRuns {
    /// Each run as (first frame, one past the last frame).
    pub spans: Vec<(usize, usize)>,
    /// The index into `spans` of the run each frame lies in.
    pub of: Vec<u32>,
}

impl LabelRuns {
    pub fn new(frames: &[Option<Label>]) -> LabelRuns {
        let spans = label_runs(frames);
        let mut of = vec![0; frames.len()];
        for (index, &(start, end)) in spans.iter().enumerate() {
            of[start..end].fill(index as u32);
        }
        LabelRuns { spans, of }
    }

    /// Returns the run that the frame lies in.
    pub fn span_at(&self, frame: usize) -> (usize, usize) {
        self.spans[self.of[frame] as usize]
    }
}

/// Splits the frames into runs of labels that `matches` counts as equal.
pub fn label_runs_by(frames: &[Option<Label>], matches: fn(&Label, &Label) -> bool) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start = 0;
    for frame in 1..=frames.len() {
        if frame == frames.len() || !is_same(&frames[frame], &frames[start], matches) {
            runs.push((start, frame));
            start = frame;
        }
    }
    runs
}

fn is_same(a: &Option<Label>, b: &Option<Label>, matches: fn(&Label, &Label) -> bool) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => matches(a, b),
        (None, None) => true,
        _ => false,
    }
}
