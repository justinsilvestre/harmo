//! Where a cadence's chords fall in the meter, as `cadence.arrival_meter` weighs it.

use super::chords::{MAJOR_THIRD, slices_in};
use super::restatement::ends_under_fermata;
use crate::engine::model::KeySegment;
use crate::rules::chord::cadential::dominant::six_four_bass;
use crate::score::slicing::Slice;

/// The weakest metric level that counts as a strong beat: a downbeat, or the middle of a bar in duple meter.
pub(super) const STRONG_BEAT: u8 = 3;

/// How far past an arrival the listener hears a fermata end, in quarter notes.
const HEARD_AHEAD: f64 = 2.0;

/// Why the meter allows an authentic or deceptive cadence to arrive where it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArrivalMeter {
    /// The arrival begins on a strong beat.
    Strong,
    /// The arrival begins on a stronger beat than its dominant.
    Stronger,
    /// The arrival begins on a beat as strong as its dominant's.
    AsStrong,
    /// A fermata ends over the arrival, which takes it out of the meter.
    Fermata,
}

/// Returns why the meter allows the arrival after its dominant, or `None` when it does not.
pub(super) fn authentic_meter(
    slices: &[Slice],
    arrival: &KeySegment,
    dominant: &KeySegment,
) -> Option<ArrivalMeter> {
    let (at, before) = (level(slices, arrival), dominant_level(slices, dominant));
    let onset = arrival.heard.start as usize;
    if at >= STRONG_BEAT {
        Some(ArrivalMeter::Strong)
    } else if at > before {
        Some(ArrivalMeter::Stronger)
    } else if at == before {
        Some(ArrivalMeter::AsStrong)
    } else if ends_under_fermata(slices, onset, HEARD_AHEAD) {
        Some(ArrivalMeter::Fermata)
    } else {
        None
    }
}

/// Returns whether the meter allows an authentic cadence to arrive at slice `at` after a dominant that begins at slice
/// `dominant`, as `authentic_meter` does.
pub(super) fn authentic_level(slices: &[Slice], dominant: usize, at: usize) -> bool {
    let level = slices[at].metric_level;
    level >= STRONG_BEAT
        || level >= slices[dominant].metric_level
        || ends_under_fermata(slices, at, HEARD_AHEAD)
}

/// Returns whether `last` begins on a strong beat, or on a stronger beat than `before`.
pub(super) fn is_strong_arrival(slices: &[Slice], last: &KeySegment, before: &KeySegment) -> bool {
    level(slices, last) >= STRONG_BEAT || level(slices, last) > level(slices, before)
}

/// Returns the metric level from which an authentic or deceptive cadence counts its dominant. A segment of the
/// dominant that opens with its cadential six-four counts from where the six-four resolves, the first slice
/// that sounds the dominant's third, as the dominant does where the six-four is a segment of its own.
pub(super) fn dominant_level(slices: &[Slice], dominant: &KeySegment) -> u8 {
    let root = dominant.heard.chord.root;
    let sounding = slices_in(dominant, slices);
    let resolves = |slice: &&Slice| slice.notes.iter().any(|note| note.tpc == root + MAJOR_THIRD);
    let resolution = (six_four_bass(&sounding[0]) == Some(root)).then(|| sounding.iter().find(resolves));
    resolution.flatten().map_or(level(slices, dominant), |slice| slice.metric_level)
}

/// Returns the metric level at which the segment begins.
pub(super) fn level(slices: &[Slice], segment: &KeySegment) -> u8 {
    slices[segment.heard.start as usize].metric_level
}
