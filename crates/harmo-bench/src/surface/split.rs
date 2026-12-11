//! Classifies each span of an analysis's labels by whether the notes sounding under it spell its chord.

use crate::surface::fit::{PcSet, PcWeights, SurfaceClass, classify};
use harmo::pitch::{Tpc, pitch_class};
use harmo::score::frames::{FRAME, label_runs};
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;

/// Overlaps shorter than this, in quarter notes, come from rounding at the frame grid and are left out.
const OVERLAP_EPSILON: f64 = 1e-6;

/// Returns the class of each frame: that of the span of equal labels it lies in,
/// or `None` where the frame has no label.
pub fn surface_classes(slices: &[Slice], labels: &[Option<Label>]) -> Vec<Option<SurfaceClass>> {
    let mut classes = vec![None; labels.len()];
    for (start, end) in label_runs(labels) {
        let Some(label) = &labels[start] else {
            continue;
        };
        let weights = pc_weights(&sounding_notes(slices, frame_times(start, end)));
        let class = classify(pitch_class(label.root), chord_set(label), &weights);
        classes[start..end].fill(Some(class));
    }
    classes
}

/// Returns the time span, in quarter notes, of the frames from `start` up to `end`.
pub fn frame_times(start: usize, end: usize) -> (f64, f64) {
    (start as f64 * FRAME, end as f64 * FRAME)
}

/// Returns how long each spelled pitch sounds within the span, in order of first sounding.
/// Each note adds the part of its duration inside the span, so a doubled pitch counts once per note.
pub fn sounding_notes(slices: &[Slice], (start, end): (f64, f64)) -> Vec<(Tpc, f64)> {
    let mut sounding: Vec<(Tpc, f64)> = Vec::new();
    let first = slices.partition_point(|s| s.start + s.duration <= start);
    for slice in slices[first..].iter().take_while(|s| s.start < end) {
        let overlap = (slice.start + slice.duration).min(end) - slice.start.max(start);
        for note in slice.notes.iter().filter(|_| overlap > OVERLAP_EPSILON) {
            match sounding.iter_mut().find(|(tpc, _)| *tpc == note.tpc) {
                Some((_, duration)) => *duration += overlap,
                None => sounding.push((note.tpc, overlap)),
            }
        }
    }
    sounding
}

/// Sums the durations of spelled pitches by pitch class.
pub fn pc_weights(sounding: &[(Tpc, f64)]) -> PcWeights {
    let mut weights = [0.0; 12];
    for &(tpc, duration) in sounding {
        weights[pitch_class(tpc) as usize] += duration;
    }
    weights
}

/// Returns the pitch classes of the chord a label names.
pub fn chord_set(label: &Label) -> PcSet {
    label.chord().members().fold(0, |set, tpc| set | 1 << pitch_class(tpc))
}
