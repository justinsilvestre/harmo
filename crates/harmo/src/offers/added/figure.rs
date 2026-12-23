//! The figure heard at the beat inside a reading's harmony: the chord member in the bass and whether the seventh
//! sounds, the harmony (key, root and triad) being the reading's.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::beat::{BEAT_LEVEL, unit};
use crate::offers::beat_figure::figure_over;
use crate::offers::layer::ChordName;

/// Returns the figure heard at the beat of the slice heard now inside the hypothesis's harmony, if it has a segment
/// then: from the beat's onset, or the segment's start if later, to the moment. The rest of the beat has yet to sound
/// at the moment.
pub fn beat_figure(heard: &Heard, hypothesis: KeyHypothesisId) -> Option<ChordName> {
    let segment = heard.segment_at(hypothesis, heard.now())?;
    let (slices, now) = (heard.slices(), heard.now());
    let start = unit(slices, now, BEAT_LEVEL).onset.max(segment.heard.start as usize);
    Some(ChordName::of(&figure_over(&slices[start..=now], segment.label())))
}
