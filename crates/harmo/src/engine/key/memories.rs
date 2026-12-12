//! Where the search keeps each key hypothesis's memory (see `crate::memory::key`).

use crate::engine::layers::Layers;
use crate::engine::model::KeyHypothesisId;
use crate::memory::key::KeyMemory;
use crate::memory::key::play::KeysNow;
use crate::score::slicing::Slice;

/// The memory of every key hypothesis, stored once for each segment:
/// the hypotheses that continue a segment share the memory stored where it opened.
#[derive(Clone, Debug, Default)]
pub struct KeyMemories {
    /// The position in `items` of each key hypothesis's memory.
    of: Vec<u32>,
    items: Vec<KeyMemory>,
    /// For each key hypothesis, the keys in play at its slice, where the search that holds a listener state
    /// worked them out.
    now: Vec<Option<KeysNow>>,
}

impl KeyMemories {
    pub const fn new() -> KeyMemories {
        KeyMemories { of: Vec::new(), items: Vec::new(), now: Vec::new() }
    }

    /// Returns what a hypothesis remembers as its latest segment opened.
    pub fn get(&self, hypothesis: KeyHypothesisId) -> &KeyMemory {
        &self.items[self.of[hypothesis.0 as usize] as usize]
    }

    /// Returns the memories of the first `count` key hypotheses stored, and of no later one.
    pub fn of_first(&self, count: usize) -> KeyMemories {
        let of = self.of[..count.min(self.of.len())].to_vec();
        let items = of.iter().max().map_or(0, |&position| position as usize + 1);
        let now = self.now[..count.min(self.now.len())].to_vec();
        KeyMemories { of, items: self.items[..items].to_vec(), now }
    }

    /// Returns the keys in play at a hypothesis's slice, where the search worked them out.
    pub fn keys_now(&self, hypothesis: KeyHypothesisId) -> Option<KeysNow> {
        self.now.get(hypothesis.0 as usize).copied().flatten()
    }

    /// Records the keys in play at the slice of the hypotheses stored from `first` on, in order.
    pub fn record_keys_now(&mut self, first: KeyHypothesisId, keys: impl IntoIterator<Item = KeysNow>) {
        self.now.resize(first.0 as usize, None);
        self.now.extend(keys.into_iter().map(Some));
    }
}

impl Layers {
    /// Returns what a hypothesis remembers once its last segment closes, as it is now. The keys in play are those
    /// worked out at the hypothesis's slice, where the search worked them out.
    pub fn closed_memory(&self, hypothesis: KeyHypothesisId, slices: &[Slice]) -> KeyMemory {
        let segment = self.segment(hypothesis);
        let play = self.key_memory.keys_now(hypothesis).map(|now| now.play);
        self.key_memory.get(hypothesis).closing(&segment, slices, play)
    }

    /// Forms the memory of each key hypothesis stored since the last one remembered.
    /// A hypothesis that continues its segment shares its parent's memory; one that opens a segment
    /// remembers what the hypothesis before it remembered once its last segment closed.
    pub fn remember(&mut self, slices: &[Slice]) {
        for index in self.key_memory.of.len()..self.key.len() {
            let hypothesis = *self.key.get(KeyHypothesisId::new(index as u32));
            let memories = &self.key_memory;
            let position = if hypothesis.parent != hypothesis.previous {
                memories.of[hypothesis.parent.0 as usize]
            } else {
                let opened = self.segment(KeyHypothesisId::new(index as u32));
                let memory = if hypothesis.previous == KeyHypothesisId::NONE {
                    KeyMemory::opening(&opened)
                } else {
                    let closed = self.closed_memory(hypothesis.previous, slices);
                    closed.entering(opened.function.key, opened.heard.start)
                };
                self.key_memory.items.push(memory);
                self.key_memory.items.len() as u32 - 1
            };
            self.key_memory.of.push(position);
        }
    }
}
