//! What the hooks of the key layer receive. They may read the chord layer's state,
//! as a later layer interprets an earlier one.

use crate::engine::layers::history::History;
use crate::engine::model::{Function, KeyHypothesisId, KeySegment, Reading};
use crate::memory::key::KeyMemory;
use crate::memory::pitch::PitchMemory;
use crate::score::slicing::Slice;

pub struct KeySliceContext<'a> {
    pub slice: &'a Slice,
    /// The slice after this one in the score, if any.
    pub next_slice: Option<&'a Slice>,
    /// Every slice of the score, for rules that weigh the musical context around this slice.
    pub slices: &'a [Slice],
    /// The index of this slice in `slices`.
    pub index: usize,
    pub reading: &'a Reading,
    /// True when the slice opens the segment.
    pub is_opening: bool,
    /// What the listener remembers of the pitch classes heard up to and including the slice.
    pub pitch: &'a PitchMemory,
}

impl<'a> KeySliceContext<'a> {
    /// Returns the context for scoring slice `index` of the score against a reading,
    /// given the score's slices and the pitch memory of each slice up to it at least.
    pub fn at(
        (slices, pitch): (&'a [Slice], &'a [PitchMemory]),
        index: usize,
        reading: &'a Reading,
        is_opening: bool,
    ) -> KeySliceContext<'a> {
        let (slice, next_slice, pitch) = (&slices[index], slices.get(index + 1), &pitch[index]);
        KeySliceContext { slice, next_slice, slices, index, reading, is_opening, pitch }
    }
}

pub struct KeyTransitionContext<'a> {
    /// The segment being closed, or `None` at the start of the piece.
    pub previous: Option<&'a KeySegment>,
    pub next: &'a Reading,
    pub slice: &'a Slice,
    pub history: KeyHistory<'a>,
    /// What the interpretation remembers once the history's most recent segment closes,
    /// or `None` where the history holds no segment.
    pub memory: Option<KeyMemory>,
}

impl<'a> KeyTransitionContext<'a> {
    pub fn new(
        previous: Option<&'a KeySegment>,
        next: &'a Reading,
        slice: &'a Slice,
        history: KeyHistory<'a>,
    ) -> KeyTransitionContext<'a> {
        KeyTransitionContext { previous, next, slice, history, memory: history.remembered_if_any() }
    }

    /// Returns the context for departure hooks if the transition leaves the previous segment's key.
    pub fn departure(&self) -> Option<KeyDepartureContext<'a>> {
        let previous = self.previous.filter(|p| p.function.key != self.next.function.key)?;
        Some(KeyDepartureContext { previous, slice: self.slice, history: self.history, memory: self.memory })
    }

    /// Returns what the interpretation remembers once the history's most recent segment closes.
    /// The history must hold a segment.
    pub fn remembered(&self) -> KeyMemory {
        self.memory.expect("a transition's memory needs a segment before it")
    }
}

pub struct KeyDepartureContext<'a> {
    /// The segment being closed.
    pub previous: &'a KeySegment,
    /// The slice that opens the new segment.
    pub slice: &'a Slice,
    pub history: KeyHistory<'a>,
    /// What the interpretation remembers once the history's most recent segment closes,
    /// or `None` where the history holds no segment.
    pub memory: Option<KeyMemory>,
}

impl<'a> KeyDepartureContext<'a> {
    pub fn new(
        previous: &'a KeySegment,
        slice: &'a Slice,
        history: KeyHistory<'a>,
    ) -> KeyDepartureContext<'a> {
        KeyDepartureContext { previous, slice, history, memory: history.remembered_if_any() }
    }

    /// Returns what the interpretation remembers once the history's most recent segment closes.
    /// The history must hold a segment.
    pub fn remembered(&self) -> KeyMemory {
        self.memory.expect("a departure's memory needs a segment before it")
    }
}

pub struct KeyCloseContext<'a> {
    pub segment: &'a KeySegment,
    /// The slices covered by the segment.
    pub slices: &'a [Slice],
    /// The slice that opens the following segment, if any.
    pub next_slice: Option<&'a Slice>,
    /// The segments up to this one, most recent first, beginning with this segment.
    pub history: KeyHistory<'a>,
}

/// Read-only access to the segments preceding a transition, most recent first,
/// as the key layer reads them.
pub type KeyHistory<'a> = History<'a, Function>;

impl<'a> KeyHistory<'a> {
    pub fn segments(self) -> impl Iterator<Item = KeySegment> + 'a {
        let layers = self.layers;
        layers.key.path_back(self.last).map(|hypothesis| layers.segment(hypothesis))
    }

    /// Returns what the interpretation remembered as its most recent segment opened.
    /// The history must hold a segment.
    pub fn remembered_before(self) -> KeyMemory {
        *self.layers.key_memory.get(self.last)
    }

    /// Returns what the interpretation remembers once its most recent segment closes, as it is now.
    /// The history must hold a segment.
    pub fn remembered(self) -> KeyMemory {
        self.remembered_before().after(&self.layers.segment(self.last), self.slices)
    }

    /// Returns what the interpretation remembers once its most recent segment closes,
    /// or `None` where the history holds no segment.
    pub fn remembered_if_any(self) -> Option<KeyMemory> {
        (self.last != KeyHypothesisId::NONE).then(|| self.remembered())
    }

    /// Returns the pitch memory at a slice already heard.
    pub fn pitch_at(self, index: usize) -> &'a PitchMemory {
        &self.layers.pitch[index]
    }

    /// Returns the history of the segments before the most recent one.
    pub fn earlier(self) -> KeyHistory<'a> {
        if self.last == KeyHypothesisId::NONE {
            return self;
        }
        KeyHistory { last: self.layers.key.get(self.last).previous, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::Function;
    use crate::engine::test_layers::key_segment;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn reading(tonic: &str) -> Reading {
        let tpc = tpc_from_name(tonic).unwrap();
        let chord = Chord::new(tpc, Quality::Major);
        Reading { chord, function: Function::diatonic(Key::new(tpc, Mode::Major)) }
    }

    fn slice() -> Slice {
        let (start, duration, notes, measure, metric_level, phrase) = (0.0, 1.0, vec![], 0, 0, 0);
        Slice {
            start,
            duration,
            notes,
            measure,
            metric_level,
            phrase,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Reports whether a transition from the given previous key to C major is a departure.
    fn is_departure(previous: Option<&str>) -> bool {
        let (previous, next, slice) =
            (previous.map(|tonic| key_segment(reading(tonic))), reading("C"), slice());
        let history = KeyHistory::empty(&[]);
        KeyTransitionContext::new(previous.as_ref(), &next, &slice, history).departure().is_some()
    }

    #[test]
    fn a_transition_to_another_key_is_a_departure() {
        assert!(is_departure(Some("G")));
    }

    #[test]
    fn a_transition_within_the_key_is_not_a_departure() {
        assert!(!is_departure(Some("C")));
    }

    #[test]
    fn the_opening_segment_departs_from_nothing() {
        assert!(!is_departure(None));
    }

    #[test]
    fn the_earlier_history_starts_with_the_segment_before_the_last() {
        let path =
            crate::engine::test_layers::path_of(&[key_segment(reading("G")), key_segment(reading("C"))]);
        let history = crate::engine::test_layers::history_after(&path, &[]);
        let first = history.earlier().segments().next().map(|s| s.function.key);
        assert_eq!(first, Some(reading("G").function.key));
    }
}
