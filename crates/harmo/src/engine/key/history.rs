//! What an interpretation heard before a slice, as the key layer reads it.

use crate::engine::layers::history::History;
use crate::engine::model::{Function, KeyHypothesisId, KeySegment};
use crate::memory::key::KeyMemory;

/// Read-only access to the segments preceding a transition, most recent first,
/// as the key layer reads them.
pub type KeyHistory<'a> = History<'a, Function>;

impl<'a> KeyHistory<'a> {
    pub fn segments(self) -> impl Iterator<Item = KeySegment> + 'a {
        let layers = self.layers;
        layers.key.path_back(self.last).map(|hypothesis| layers.segment(hypothesis))
    }

    /// Returns what the interpretation remembers once its most recent segment closes, as it is now.
    /// The history must hold a segment.
    pub fn remembered(self) -> KeyMemory {
        self.layers.closed_memory(self.last, self.slices)
    }

    /// Returns what the interpretation remembers once its most recent segment closes,
    /// or `None` where the history holds no segment.
    pub fn remembered_if_any(self) -> Option<KeyMemory> {
        (self.last != KeyHypothesisId::NONE).then(|| self.remembered())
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
    use crate::engine::model::{Function, Reading};
    use crate::engine::test_layers::key_segment;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn reading(tonic: &str) -> Reading {
        let tpc = tpc_from_name(tonic).unwrap();
        let chord = Chord::new(tpc, Quality::Major);
        Reading { chord, function: Function::diatonic(Key::new(tpc, Mode::Major)) }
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
