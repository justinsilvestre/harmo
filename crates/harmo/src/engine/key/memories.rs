//! Where the search keeps each key hypothesis's memory (see `crate::memory::key`).

use crate::engine::layers::Layers;
use crate::engine::model::KeyHypothesisId;
use crate::memory::key::KeyMemory;
use crate::score::slicing::Slice;

/// The memory of every key hypothesis, stored once for each segment:
/// the hypotheses that continue a segment share the memory stored where it opened.
#[derive(Clone, Debug, Default)]
pub struct KeyMemories {
    /// The position in `items` of each key hypothesis's memory.
    of: Vec<u32>,
    items: Vec<KeyMemory>,
}

impl KeyMemories {
    pub const fn new() -> KeyMemories {
        KeyMemories { of: Vec::new(), items: Vec::new() }
    }

    /// Returns what a hypothesis remembers as its latest segment opened.
    pub fn get(&self, hypothesis: KeyHypothesisId) -> &KeyMemory {
        &self.items[self.of[hypothesis.0 as usize] as usize]
    }

    /// Returns the memories of the first `count` key hypotheses stored, and of no later one.
    pub fn of_first(&self, count: usize) -> KeyMemories {
        let of = self.of[..count.min(self.of.len())].to_vec();
        let items = of.iter().max().map_or(0, |&position| position as usize + 1);
        KeyMemories { of, items: self.items[..items].to_vec() }
    }
}

impl Layers {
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
                    let left = self.segment(hypothesis.previous);
                    let closed = memories.get(hypothesis.previous).after(&left, slices);
                    closed.entering(opened.function.key, opened.heard.start)
                };
                self.key_memory.items.push(memory);
                self.key_memory.items.len() as u32 - 1
            };
            self.key_memory.of.push(position);
        }
    }
}
