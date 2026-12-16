//! What the search proposes at one slice before pruning,
//! and how the hypotheses that pruning keeps are stored.

use crate::engine::bass::Bass;
use crate::engine::hypothesis::{Hypothesis, HypothesisId};
use crate::engine::layers::{Layers, Store};
use crate::engine::model::{ChordSegment, Function, KeyHypothesisId, KeySegment};
use crate::engine::parents::{Level, rival_level};
use crate::engine::search::DetailConfig;
use std::marker::PhantomData;

/// The index of a hypothesis of the layer whose unit is `U`
/// among those proposed at one slice, before they are stored.
pub struct PendingId<U>(pub u32, PhantomData<fn() -> U>);

impl<U> PendingId<U> {
    pub const fn new(index: u32) -> PendingId<U> {
        PendingId(index, PhantomData)
    }
}

// These are written out because deriving them would require them of `U` as well.
impl<U> Clone for PendingId<U> {
    fn clone(&self) -> PendingId<U> {
        *self
    }
}

impl<U> Copy for PendingId<U> {}

impl<U> PartialEq for PendingId<U> {
    fn eq(&self, other: &PendingId<U>) -> bool {
        self.0 == other.0
    }
}

impl<U> Eq for PendingId<U> {}

impl<U> std::hash::Hash for PendingId<U> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<U> std::fmt::Debug for PendingId<U> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "PendingId({})", self.0)
    }
}

/// The index of a chord hypothesis among those proposed at one slice.
pub type PendingChordHypothesisId = PendingId<ChordSegment>;

/// A hypothesis proposed at one slice, which reads one of the chord hypotheses proposed with it.
pub type PendingKeyHypothesis = Hypothesis<Function, PendingChordHypothesisId>;

/// The hypotheses of one layer proposed at one slice, each reading an `R`.
pub struct Proposed<U, R> {
    pub hypotheses: Vec<Hypothesis<U, R>>,
}

impl<U, R> Proposed<U, R> {
    pub fn with_capacity(capacity: usize) -> Proposed<U, R> {
        Proposed { hypotheses: Vec::with_capacity(capacity) }
    }

    pub fn get(&self, id: PendingId<U>) -> &Hypothesis<U, R> {
        &self.hypotheses[id.0 as usize]
    }

    pub fn add(&mut self, hypothesis: Hypothesis<U, R>) -> PendingId<U> {
        self.hypotheses.push(hypothesis);
        PendingId::new(self.hypotheses.len() as u32 - 1)
    }
}

impl Proposed<ChordSegment, u32> {
    /// Adds a chord hypothesis, followed by a copy for each rival bass that the bass rules
    /// came to hear apart from the bass since the evidence `before`, and returns their indices.
    /// Each copy scores the cost of following its rival below the hypothesis.
    pub fn add_with_rivals(
        &mut self,
        hypothesis: Hypothesis<ChordSegment, u32>,
        before: &Bass,
    ) -> std::ops::Range<u32> {
        let first = self.hypotheses.len() as u32;
        if hypothesis.unit.bass.follows_answer {
            self.hypotheses.extend(crate::engine::search::listener::bass::answers(hypothesis, before));
            return first..self.hypotheses.len() as u32;
        }
        let rivals = hypothesis.unit.bass.new_rivals(before);
        self.hypotheses.push(hypothesis);
        let follow = |bass: Bass| {
            crate::engine::unscored::touched("bass rival cost");
            Hypothesis {
                unit: ChordSegment { bass, ..hypothesis.unit },
                score: hypothesis.score - bass.rival_cost,
                ..hypothesis
            }
        };
        self.hypotheses.extend(rivals.into_iter().map(follow));
        first..self.hypotheses.len() as u32
    }

    /// Returns the chord hypotheses that `add_with_rivals` added, each with the level at which
    /// a hypothesis that reads it is held, when the one it extends or opens after is held at `level`.
    /// A copy that follows a rival bass is held at the level its rival's kind gives,
    /// and left out when none may follow it from `level`.
    pub fn levels_of(
        &self,
        added: std::ops::Range<u32>,
        level: Level,
        detail: &DetailConfig,
    ) -> Vec<(PendingChordHypothesisId, Level)> {
        let rival = |index: u32| {
            let kind = self.hypotheses[index as usize].unit.bass.rival_kind;
            rival_level(kind, level, detail).map(|level| (PendingId::new(index), level))
        };
        let first = (PendingId::new(added.start), level);
        std::iter::once(first).chain((added.start + 1..added.end).filter_map(rival)).collect()
    }
}

/// What the search proposes at one slice, before pruning, in every layer:
/// hypotheses, each extending or opening after one in the beam,
/// those held at another level of detail than the beam's (see `search::DetailConfig`),
/// and the new chord hypotheses that they read.
pub struct Pending {
    pub chord: Proposed<ChordSegment, u32>,
    pub key: Proposed<Function, PendingChordHypothesisId>,
    pub detail: Proposed<Function, PendingChordHypothesisId>,
    /// For each hypothesis in `key`, the first slice of the key area its last segment is heard in,
    /// or empty where pruning does not need it (see `Config::hearings_per_key`).
    pub area_starts: Vec<u32>,
    /// The hearings merged into each new segment proposed, by its key (see `merged`).
    pub merged: crate::engine::merged::PendingMerged,
}

impl Pending {
    /// Returns the proposed hypotheses held at `level`.
    pub fn at(&mut self, level: Level) -> &mut Proposed<Function, PendingChordHypothesisId> {
        match level {
            Level::Beam => &mut self.key,
            Level::Detail => &mut self.detail,
        }
    }

    /// Returns the score of the complete interpretation that a proposed hypothesis ends:
    /// its chord hypothesis's score plus its own.
    #[track_caller]
    pub fn score(&self, hypothesis: &PendingKeyHypothesis) -> f32 {
        crate::engine::unscored::touched("pending hypothesis score");
        self.chord.get(hypothesis.reads).score + hypothesis.score
    }

    /// Records where the key area of each hypothesis in `key` began: where the listener holding it began to hear
    /// the music in the key of its last segment. A hypothesis that continues its segment, or opens one in the key
    /// held before it, keeps its area; one that opens a segment in another key begins one.
    pub fn remember_area_starts(&mut self, layers: &Layers) {
        let start = |hypothesis: &PendingKeyHypothesis| {
            let segment = self.segment(hypothesis);
            if hypothesis.parent == KeyHypothesisId::NONE {
                return segment.heard.start;
            }
            let held = layers.key_memory.get(hypothesis.parent).held;
            let opens_area = hypothesis.parent == hypothesis.previous && held.key != segment.function.key;
            if opens_area { segment.heard.start } else { held.start }
        };
        self.area_starts = self.key.hypotheses.iter().map(start).collect();
    }

    /// Returns the segment that a proposed hypothesis ends in, as the key layer reads it.
    pub fn segment(&self, hypothesis: &PendingKeyHypothesis) -> KeySegment {
        KeySegment { heard: self.chord.get(hypothesis.reads).unit, function: hypothesis.unit }
    }
}

/// Adds the kept hypotheses to the layers, with the pending chord hypotheses that they read,
/// in the order in which the hypotheses first read them, as each layer's ranking at the next slice.
/// Then adds the kept hypotheses at another level of detail, and the chord hypotheses that only they read,
/// as each layer's detail at that slice.
/// Returns the new beam and the new hypotheses at another level of detail.
pub fn commit(
    layers: &mut Layers,
    chord: &Proposed<ChordSegment, u32>,
    kept: Vec<PendingKeyHypothesis>,
    detail: Vec<PendingKeyHypothesis>,
) -> (Vec<KeyHypothesisId>, Vec<KeyHypothesisId>) {
    layers.chord.begin_slice();
    layers.key.begin_slice();
    let mut stored = vec![HypothesisId::NONE; chord.hypotheses.len()];
    let beam = store_kept(layers, chord, &mut stored, kept);
    if detail.is_empty() {
        return (beam, Vec::new());
    }
    layers.chord.begin_detail();
    layers.key.begin_detail();
    (beam, store_kept(layers, chord, &mut stored, detail))
}

/// Stores kept hypotheses, and each pending chord hypothesis that they read the first time one reads it.
fn store_kept(
    layers: &mut Layers,
    chord: &Proposed<ChordSegment, u32>,
    stored: &mut [HypothesisId<ChordSegment>],
    kept: Vec<PendingKeyHypothesis>,
) -> Vec<KeyHypothesisId> {
    let first = layers.key.len() as u32;
    for hypothesis in kept {
        let reads = store_once(&mut layers.chord, chord, stored, hypothesis.reads, |slice| slice);
        layers.key.push(hypothesis.reading(reads));
    }
    (first..layers.key.len() as u32).map(HypothesisId::new).collect()
}

/// Stores a proposed hypothesis of a lower layer the first time a kept hypothesis reads it,
/// and returns its index in the store. `stored` holds the index of each proposed hypothesis stored so far,
/// and `stored_reads` gives the stored index of what a proposed hypothesis reads.
fn store_once<U: Copy, R: Copy, S>(
    store: &mut Store<U, S>,
    proposed: &Proposed<U, R>,
    stored: &mut [HypothesisId<U>],
    id: PendingId<U>,
    stored_reads: impl FnOnce(R) -> S,
) -> HypothesisId<U> {
    let index = id.0 as usize;
    if stored[index] == HypothesisId::NONE {
        let hypothesis = proposed.hypotheses[index];
        stored[index] = store.push(hypothesis.reading(stored_reads(hypothesis.reads)));
    }
    stored[index]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::chord::hooks::RivalKind;
    use crate::engine::model::{ChordHypothesis, Function};
    use crate::engine::test_layers::chord_segment;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    /// Three pending chord hypotheses, of C, F and G major, opening on slice 1 after nothing.
    fn chord_hypotheses() -> Vec<ChordHypothesis> {
        let chord_hypothesis = |root: &str| {
            let unit = chord_segment(Chord::new(tpc_from_name(root).unwrap(), Quality::Major));
            let none = HypothesisId::NONE;
            Hypothesis { parent: none, previous: none, reads: 1, unit, score: 0.0, admitted: None }
        };
        vec![chord_hypothesis("C"), chord_hypothesis("F"), chord_hypothesis("G")]
    }

    /// Commits a pending hypothesis for each given pending chord hypothesis, in order,
    /// into layers that already hold one chord hypothesis. Returns the root of each stored chord hypothesis,
    /// and the stored chord hypothesis of each stored hypothesis.
    fn committed(readers: &[u32]) -> (Vec<String>, Vec<u32>) {
        let layers = committed_layers(readers);
        let roots =
            layers.chord.hypotheses.iter().map(|h| crate::pitch::tpc_name(h.unit.chord.root)).collect();
        (roots, layers.key.hypotheses.iter().map(|h| h.reads.0).collect())
    }

    /// Commits a pending hypothesis for each given pending chord hypothesis, as `committed` does.
    fn committed_layers(readers: &[u32]) -> Layers {
        let function = Function::diatonic(Key::new(tpc_from_name("C").unwrap(), Mode::Major));
        let mut layers = Layers::default();
        layers.chord.push(chord_hypotheses()[0]);
        let pending = |&chord_hypothesis: &u32| Hypothesis {
            parent: HypothesisId::NONE,
            previous: HypothesisId::NONE,
            reads: PendingId::new(chord_hypothesis),
            unit: function,
            score: 0.0,
            admitted: None,
        };
        let proposed = Proposed { hypotheses: chord_hypotheses() };
        commit(&mut layers, &proposed, readers.iter().map(pending).collect(), Vec::new());
        layers
    }

    #[test]
    fn the_chord_ranking_holds_each_chord_hypothesis_once_at_the_rank_of_its_best_reader() {
        let layers = committed_layers(&[2, 0, 2]);
        let ranking = layers.chord.ranking(0).unwrap();
        assert_eq!(ranking.iter().map(|h| h.0).collect::<Vec<_>>(), vec![1, 2]);
    }

    #[test]
    fn the_key_ranking_holds_the_kept_hypotheses_in_order() {
        let layers = committed_layers(&[2, 0, 2]);
        assert_eq!(layers.key.ranking(0).unwrap().iter().map(|h| h.0).collect::<Vec<_>>(), vec![0, 1, 2]);
    }

    #[test]
    fn chord_hypotheses_that_no_kept_hypothesis_reads_are_not_stored() {
        assert_eq!(committed(&[1]), (vec!["C".into(), "F".into()], vec![1]));
    }

    #[test]
    fn chord_hypotheses_are_stored_in_the_order_that_hypotheses_first_read_them() {
        assert_eq!(committed(&[2, 0, 2]), (vec!["C".into(), "G".into(), "C".into()], vec![1, 2, 1]));
    }

    #[test]
    fn chord_hypotheses_in_order_are_stored_in_order() {
        assert_eq!(
            committed(&[0, 1, 2]),
            (vec!["C".into(), "C".into(), "F".into(), "G".into()], vec![1, 2, 3])
        );
    }

    /// Returns the levels of a chord hypothesis and a copy following a rival bass of the given kind,
    /// read from a hypothesis held at `level`, with hypotheses held beside the beam.
    fn levels(kind: RivalKind, level: Level) -> Vec<Level> {
        let mut hypotheses = chord_hypotheses();
        hypotheses[1].unit.bass = Bass { follows: 1, rival_kind: kind, ..Bass::default() };
        let proposed = Proposed { hypotheses };
        let detail = DetailConfig { width: 8, chord_width: 4 };
        proposed.levels_of(0..2, level, &detail).into_iter().map(|(_, level)| level).collect()
    }

    #[test]
    fn a_copy_following_a_rival_reading_stays_in_the_beam() {
        assert_eq!(levels(RivalKind::Reading, Level::Beam), [Level::Beam, Level::Beam]);
    }

    #[test]
    fn a_copy_following_a_rival_of_detail_is_held_beside_the_beam() {
        assert_eq!(levels(RivalKind::Detail, Level::Beam), [Level::Beam, Level::Detail]);
    }

    #[test]
    fn a_copy_following_a_rival_of_detail_from_beside_the_beam_is_left_out() {
        assert_eq!(levels(RivalKind::Detail, Level::Detail), [Level::Detail]);
    }
}
