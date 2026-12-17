//! The stores of the search's layers.

pub mod history;
pub mod ranking;

use super::hypothesis::{Hypothesis, HypothesisId};
use super::key::memories::KeyMemories;
use super::merged::MergedHearings;
use super::model::{ChordHypothesis, ChordHypothesisId, ChordSegment, Function, KeyHypothesisId, KeySegment};
use crate::engine::layers::ranking::Ranking;
use crate::memory::bass::BassMemory;
use crate::memory::pitch::PitchMemory;

/// What the search keeps of every layer, in order: the chord layer's hypotheses,
/// and the key layer's hypotheses, each of which reads one chord hypothesis;
/// with what the listener remembers: the pitch memory and the bass held at each slice heard,
/// and each key hypothesis's own memory.
#[derive(Clone, Debug, Default)]
pub struct Layers {
    pub chord: Store<ChordSegment, u32>,
    pub key: Store<Function, ChordHypothesisId>,
    pub pitch: Vec<PitchMemory>,
    pub bass: Vec<BassMemory>,
    pub key_memory: KeyMemories,
    /// The hearings merged at each new segment kept, when the search records them.
    pub merged: MergedHearings,
    /// For each key hypothesis, its marks in the trial of unsettled readings (see `search::cloud`),
    /// or nothing where the trial is off.
    pub cloud: Vec<u8>,
    /// The texture of the whole piece that the chord conditions read, where `Config::texture_entry` is set
    /// (docs/design/listener-state.md, decision 37). What it hears at a slice reads no note after the report point
    /// it is asked at.
    pub texture: Option<std::sync::Arc<crate::score::texture::TextureAnalysis>>,
}

/// Layers that hold nothing.
pub static NO_LAYERS: Layers = Layers {
    chord: Store::new(),
    key: Store::new(),
    pitch: Vec::new(),
    bass: Vec::new(),
    key_memory: KeyMemories::new(),
    merged: MergedHearings::new(),
    cloud: Vec::new(),
    texture: None,
};

/// The hypotheses of the layer whose unit is `U`, each reading an `R`,
/// and each linked by index to its own layer's past.
/// Each slice's hypotheses are stored together, best first (see `ranking`),
/// followed by those held at another level of detail (see `detail`).
#[derive(Clone, Debug)]
pub struct Store<U, R> {
    pub hypotheses: Vec<Hypothesis<U, R>>,
    /// The index of the first hypothesis stored at each slice.
    pub slice_starts: Vec<u32>,
    /// The index of the first hypothesis at another level of detail stored at each slice,
    /// or `u32::MAX` where the slice stored none.
    pub detail_starts: Vec<u32>,
}

impl<U, R> Default for Store<U, R> {
    fn default() -> Store<U, R> {
        Store::new()
    }
}

impl<U, R> Store<U, R> {
    pub const fn new() -> Store<U, R> {
        Store { hypotheses: Vec::new(), slice_starts: Vec::new(), detail_starts: Vec::new() }
    }

    /// Holds hypotheses that were not stored slice by slice, so that it has no rankings.
    pub fn of(hypotheses: Vec<Hypothesis<U, R>>) -> Store<U, R> {
        Store { hypotheses, slice_starts: Vec::new(), detail_starts: Vec::new() }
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
        self.detail_starts.push(u32::MAX);
    }

    /// Marks the hypotheses pushed from now on, until the next slice,
    /// as those held at another level of detail than the beam's.
    pub fn begin_detail(&mut self) {
        if let Some(start) = self.detail_starts.last_mut() {
            *start = self.hypotheses.len() as u32;
        }
    }

    /// Returns the layer's ranking at a slice: the hypotheses stored at it in the beam, best first,
    /// or `None` if the store holds no slice of that index.
    pub fn ranking(&self, slice: usize) -> Option<Ranking<U>> {
        let (start, end) = (*self.slice_starts.get(slice)?, self.slice_end(slice));
        Some(Ranking::new(start, self.detail_starts.get(slice).map_or(end, |&detail| detail.min(end))))
    }

    /// Returns the hypotheses stored at a slice at another level of detail than the beam's, best first,
    /// or `None` if the store holds no slice of that index.
    pub fn detail(&self, slice: usize) -> Option<Ranking<U>> {
        let end = (slice < self.slice_starts.len()).then(|| self.slice_end(slice))?;
        Some(Ranking::new(self.detail_starts.get(slice).map_or(end, |&detail| detail.min(end)), end))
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
            detail_starts: self.detail_starts.iter().take(last + 1).copied().collect(),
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
            pitch: self.pitch.iter().take(last + 1).cloned().collect(),
            bass: self.bass.iter().take(last + 1).cloned().collect(),
            key_memory: self.key_memory.of_first(key.len()),
            merged: self.merged.of_first(key.len()),
            cloud: self.cloud.iter().take(key.len()).copied().collect(),
            texture: self.texture.clone(),
            key,
        }
    }

    /// Returns the score of the complete interpretation that ends in a hypothesis:
    /// its chord hypothesis's score plus its own.
    #[track_caller]
    pub fn score(&self, hypothesis: KeyHypothesisId) -> f32 {
        crate::engine::unscored::touched("history score");
        let key_hypothesis = self.key.get(hypothesis);
        self.chord.get(key_hypothesis.reads).score + key_hypothesis.score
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
