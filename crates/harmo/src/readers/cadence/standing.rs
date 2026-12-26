//! Whether a chord lies within a standing on the dominant: the passage after a half cadence that prolongs
//! its dominant, and so makes no further cadence (`cadence.standing_on_dominant`).

use super::chords::{dominant, is_root_triad};
use super::detector::Moment;
use super::reader::half_cadences_heard_by;
use crate::engine::model::KeySegment;
use crate::theory::chord::Quality;
use crate::theory::key::Key;

/// Returns whether segment `last` of the moment's segments, and every segment back to a half cadence heard
/// by the time the moment's own chord arrives, prolong the dominant of `key` (see `prolongs_dominant`).
/// Only chords that have sounded before the chord being judged are read.
pub(super) fn stands_on_dominant(moment: &Moment, last: usize, key: Key) -> bool {
    let slices = moment.slices;
    let arrives = slices[moment.segments[moment.index].heard.start as usize].start;
    if !prolongs_dominant(&moment.segments[last], key) {
        return false;
    }
    let half_cadences = half_cadences_heard_by(moment.endings, slices, arrives);
    for segment in moment.segments[..=last].iter().rev() {
        if !prolongs_dominant(segment, key) {
            return false;
        }
        let onset = slices[segment.heard.start as usize].start;
        let is_half_cadence = half_cadences.iter().any(|&time| (time - onset).abs() < 1e-6);
        if is_half_cadence && is_dominant_triad(segment, key) {
            return true;
        }
    }
    false
}

/// Returns whether the segment prolongs the dominant of `key`: the dominant triad or seventh chord in any
/// position, or any chord of the key over the dominant in the bass, such as its six-four or a neighbor
/// above a dominant pedal.
pub(super) fn prolongs_dominant(segment: &KeySegment, key: Key) -> bool {
    let chord = segment.heard.chord;
    let is_dominant_harmony = segment.function.tonicized.is_none()
        && chord.root == dominant(key)
        && matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let is_over_pedal = segment.heard.bass_tpc() == dominant(key);
    segment.function.key == key && (is_dominant_harmony || is_over_pedal)
}

fn is_dominant_triad(segment: &KeySegment, key: Key) -> bool {
    segment.function.tonicized.is_none() && is_root_triad(segment, dominant(key))
}
