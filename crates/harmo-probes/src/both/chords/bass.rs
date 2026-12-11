//! Where the bass of an expert chord left out stands in the music around the moment.

use harmo::offers::added::figure::BEAT_LEVEL;
use harmo::pitch::{Tpc, pitch_class};
use harmo::score::slicing::Slice;

/// Names where the pitch class of `bass` stands at the slice `now` and within the slices `label` (first and last,
/// inclusive) that the expert's label covers: the lowest note now, the lowest note at a slice since the onset of
/// the moment's beat, the lowest note elsewhere in the label, sounding but never lowest in the label, or silent.
pub fn bass_place(slices: &[Slice], bass: Tpc, now: usize, label: (usize, usize)) -> &'static str {
    let class = pitch_class(bass);
    let is_lowest = |i: usize| slices[i].notes.first().is_some_and(|n| pitch_class(n.tpc) == class);
    let sounds = |i: usize| slices[i].notes.iter().any(|n| pitch_class(n.tpc) == class);
    let onset = (0..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(now);
    let within = label.0.min(now)..=label.1.max(now);
    if is_lowest(now) {
        "lowest now"
    } else if (onset..now).any(is_lowest) {
        "lowest earlier in the beat"
    } else if within.clone().any(is_lowest) {
        "lowest elsewhere in the label"
    } else if within.into_iter().any(sounds) {
        "sounds, never lowest"
    } else {
        "silent"
    }
}
