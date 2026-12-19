//! The figure heard at the beat inside a reading's harmony: the chord member in the bass and whether the seventh
//! sounds, the harmony (key, root and triad) being the reading's.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::beat_figure::figure_between;
use crate::offers::layer::ChordName;

/// The metric level from which a slice's onset counts as a beat.
pub const BEAT_LEVEL: u8 = 2;

/// Returns the figure heard at the beat of the slice heard now inside the hypothesis's harmony,
/// if it has a segment then.
pub fn beat_figure(heard: &Heard, hypothesis: KeyHypothesisId) -> Option<ChordName> {
    let segment = heard.segment_at(hypothesis, heard.now())?;
    let window = beat_window(heard, segment.heard.start as usize);
    Some(ChordName::of(&figure_between(heard.slices(), segment.label(), window)))
}

/// Returns the span in which the beat's figure is read: from the beat's onset, or the segment's start
/// if later, to the end of the slice at the moment, cut at two quarter notes after the onset.
/// The rest of the beat has yet to sound at the moment.
fn beat_window(heard: &Heard, segment_start: usize) -> (f64, f64) {
    let (slices, now) = (heard.slices(), heard.now());
    let onset =
        (segment_start..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(segment_start);
    let end = slices[now].start + slices[now].duration;
    (slices[onset].start, end.min(slices[onset].start + 2.0))
}
