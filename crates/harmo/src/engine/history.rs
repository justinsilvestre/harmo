//! The readings that a hypothesis gives an earlier slice, looked up along its path.

use super::layers::Layers;
use super::model::{ChordHypothesisId, KeyHypothesisId, KeySegment, Reading};
use super::search::Analysis;
use crate::pitch::Tpc;
use crate::rules::chord::condition::change::unsettled_from;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;

/// The chord layer's reading of a slice: its chord, and the spelling of the bass that its segment ends with,
/// or has heard so far if the segment is still open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChordReading {
    pub chord: Chord,
    pub bass: Tpc,
}

/// Returns the reading that the hypothesis ending at `hypothesis` assigns to slice `at`.
pub fn reading_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<Reading> {
    segment_at(analysis, hypothesis, at).map(|s| s.reading())
}

/// Returns the chord layer's reading of slice `at` by the chord hypothesis ending at `hypothesis`,
/// with the bass of the segment holding `at` as of the slice the hypothesis ends on.
pub fn chord_reading_at(
    analysis: &Analysis,
    hypothesis: ChordHypothesisId,
    at: usize,
) -> Option<ChordReading> {
    let chord = &analysis.layers.chord;
    let mut segments = chord.path_back(hypothesis).map(|last| chord.get(last).unit);
    let segment = segments.find(|s| s.start as usize <= at)?;
    Some(ChordReading { chord: segment.chord, bass: segment.bass_tpc() })
}

/// Returns the segment that the hypothesis ending at `hypothesis` assigns to slice `at`.
pub fn segment_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<KeySegment> {
    let layers = &analysis.layers;
    layers.key.path_back(hypothesis).map(|last| layers.segment(last)).find(|s| s.heard.start as usize <= at)
}

/// Returns the slice from which a history that goes on from the segment `before` to `next` at slice `opening`
/// withholds `before`'s reading, if it does: `before`'s chord was kept through another chord the notes state, which
/// was a chord, not its embellishment, and the history goes on to a chord with another root without its return
/// (`change::unsettled_from`, decision 9). The history goes on, with its keys and its other readings, but its reading
/// of `before`'s span from where the other chord entered is no longer one the listener holds, so no reading offered
/// at a moment there takes its label from `before` along it. A history that has not gone on to `next` yet still
/// gives it. The test reads the notes up to the opening and no further.
pub fn withheld_from(
    slices: &[Slice],
    before: &KeySegment,
    (opening, next): (usize, Chord),
) -> Option<usize> {
    let heard = &before.heard;
    unsettled_from(slices, (heard.chord, heard.start as usize, heard.listening.change), (opening, next))
}

/// Reports whether a history that goes on from the segment `before` to `next` at slice `opening` withholds
/// `before`'s reading of slice `at` (`withheld_from`).
pub fn withholds(slices: &[Slice], before: &KeySegment, opening: (usize, Chord), at: usize) -> bool {
    withheld_from(slices, before, opening).is_some_and(|from| from <= at)
}

/// Returns the segment that the hypothesis ending at `hypothesis` assigns to slice `at`, as the readings offered take
/// it: none where the segment that follows it on the path withholds its reading of the slice (`withholds`).
pub fn offered_segment_at(
    layers: &Layers,
    slices: &[Slice],
    hypothesis: KeyHypothesisId,
    at: usize,
) -> Option<KeySegment> {
    let mut after: Option<KeySegment> = None;
    for last in layers.key.path_back(hypothesis) {
        let segment = layers.segment(last);
        if segment.heard.start as usize <= at {
            let withheld = |next: KeySegment| {
                withholds(slices, &segment, (next.heard.start as usize, next.heard.chord), at)
            };
            return after.is_none_or(|next| !withheld(next)).then_some(segment);
        }
        after = Some(segment);
    }
    None
}
