//! The stores of the search's layers.

pub mod history;
pub mod ranking;
pub mod reasons;

use super::hypothesis::{Hypothesis, HypothesisId};
use super::key::memories::KeyMemories;
use super::listened::Listened;
use super::merged::MergedHearings;
use super::model::{ChordHypothesis, ChordHypothesisId, ChordSegment, Function, KeyHypothesisId, KeySegment};
use crate::engine::layers::ranking::Ranking;
use crate::engine::search::listener::given_up::KeysHeard;
use crate::memory::bass::BassMemory;
use crate::memory::key::left_behind::KeysBehind;

/// What the search keeps of every layer, in order: the chord layer's hypotheses,
/// and the key layer's hypotheses, each of which reads one chord hypothesis;
/// with what the listener remembers: the bass held at each slice heard,
/// and each key hypothesis's own memory.
#[derive(Clone, Debug, Default)]
pub struct Layers {
    pub chord: Store<ChordSegment, u32>,
    pub key: Store<Function, ChordHypothesisId>,
    /// For each hypothesis of the key layer, why it is held.
    pub reasons: Vec<reasons::WhyHeld>,
    pub bass: Vec<BassMemory>,
    /// The keys that the music has left behind after each slice heard.
    pub keys_behind: Vec<KeysBehind>,
    pub key_memory: KeyMemories,
    /// What every history had heard of the keys at once after each slice, which its own chord does not give
    /// (`engine::key::account`).
    pub keys_heard: Vec<KeysHeard>,
    /// The hearings merged at each new segment kept, when the search records them.
    pub merged: MergedHearings,
    /// How far the rules listened to form the states held after each slice.
    pub listened: Listened,
}

/// Layers that hold nothing.
pub static NO_LAYERS: Layers = Layers {
    chord: Store::new(),
    key: Store::new(),
    reasons: Vec::new(),
    bass: Vec::new(),
    keys_behind: Vec::new(),
    key_memory: KeyMemories::new(),
    keys_heard: Vec::new(),
    merged: MergedHearings::new(),
    listened: Listened::new(),
};

/// The hypotheses of the layer whose unit is `U`, each reading an `R`,
/// and each linked by index to its own layer's past.
/// Each slice's hypotheses are stored together, best first (see `ranking`).
#[derive(Clone, Debug)]
pub struct Store<U, R> {
    pub hypotheses: Vec<Hypothesis<U, R>>,
    /// The index of the first hypothesis stored at each slice.
    pub slice_starts: Vec<u32>,
}

impl<U, R> Default for Store<U, R> {
    fn default() -> Store<U, R> {
        Store::new()
    }
}

impl<U, R> Store<U, R> {
    pub const fn new() -> Store<U, R> {
        Store { hypotheses: Vec::new(), slice_starts: Vec::new() }
    }

    /// Holds hypotheses that were not stored slice by slice, so that it has no rankings.
    pub fn of(hypotheses: Vec<Hypothesis<U, R>>) -> Store<U, R> {
        Store { hypotheses, slice_starts: Vec::new() }
    }

    pub fn get(&self, id: HypothesisId<U>) -> &Hypothesis<U, R> {
        &self.hypotheses[id.0 as usize]
    }

    pub fn len(&self) -> usize {
        self.hypotheses.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hypotheses.is_empty()
    }

    /// Adds a hypothesis and returns its index.
    pub fn push(&mut self, hypothesis: Hypothesis<U, R>) -> HypothesisId<U> {
        self.hypotheses.push(hypothesis);
        HypothesisId::new(self.hypotheses.len() as u32 - 1)
    }

    /// Marks the hypotheses pushed from now on as those of the next slice.
    pub fn begin_slice(&mut self) {
        self.slice_starts.push(self.hypotheses.len() as u32);
    }

    /// Returns the layer's ranking at a slice: the hypotheses stored at it in the beam, best first,
    /// or `None` if the store holds no slice of that index.
    pub fn ranking(&self, slice: usize) -> Option<Ranking<U>> {
        let (start, end) = (*self.slice_starts.get(slice)?, self.slice_end(slice));
        Some(Ranking::new(start, end))
    }

    /// Returns the index after the last hypothesis stored at a slice.
    fn slice_end(&self, slice: usize) -> u32 {
        self.slice_starts.get(slice + 1).copied().unwrap_or(self.hypotheses.len() as u32)
    }

    /// Returns the store as it stood once slice `last` had been stored.
    pub fn stored_by(&self, last: usize) -> Store<U, R>
    where
        U: Clone,
        R: Clone,
    {
        let end = self.slice_end(last) as usize;
        Store {
            hypotheses: self.hypotheses[..end].to_vec(),
            slice_starts: self.slice_starts.iter().take(last + 1).copied().collect(),
        }
    }

    /// Returns the layer's ranking at every slice, in order.
    pub fn rankings(&self) -> impl DoubleEndedIterator<Item = Ranking<U>> + '_ {
        (0..self.slice_starts.len()).map(|slice| self.ranking(slice).expect("the slice is stored"))
    }

    /// Returns the last hypothesis of each segment on the path to `last`,
    /// from `last` back to the first segment. A `last` of `HypothesisId::NONE` gives no segments.
    pub fn path_back(&self, last: HypothesisId<U>) -> impl Iterator<Item = HypothesisId<U>> + '_ {
        let linked = |id: HypothesisId<U>| (id != HypothesisId::NONE).then_some(id);
        std::iter::successors(linked(last), move |&id| linked(self.get(id).previous))
    }
}

impl Layers {
    /// Returns the layers as they stood once the search had read slice `last`.
    pub fn heard_by(&self, last: usize) -> Layers {
        let key = self.key.stored_by(last);
        Layers {
            chord: self.chord.stored_by(last),
            bass: self.bass.iter().take(last + 1).cloned().collect(),
            keys_behind: self.keys_behind.iter().take(last + 1).copied().collect(),
            key_memory: self.key_memory.of_first(key.len()),
            keys_heard: self.keys_heard.iter().take(last + 1).cloned().collect(),
            merged: self.merged.of_first(key.len()),
            listened: self.listened.of_first(last + 1),
            reasons: self.reasons[..key.len()].to_vec(),
            key,
        }
    }

    /// Returns the chord hypothesis that a hypothesis reads.
    pub fn chord_hypothesis_of(&self, hypothesis: KeyHypothesisId) -> &ChordHypothesis {
        self.chord.get(self.key.get(hypothesis).reads)
    }

    /// Returns the segment that a hypothesis ends in, as the key layer reads it.
    pub fn segment(&self, hypothesis: KeyHypothesisId) -> KeySegment {
        let function = self.key.get(hypothesis).unit;
        KeySegment { heard: self.chord_hypothesis_of(hypothesis).unit, function }
    }
}
