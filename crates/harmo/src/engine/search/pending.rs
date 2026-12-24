//! What the search proposes at one slice before the tests of evidence,
//! and how the hypotheses held are stored.

use crate::engine::bass::Bass;
use crate::engine::chord::rules::Proposers;
use crate::engine::decision::Kept;
use crate::engine::hypothesis::{Hypothesis, HypothesisId};
use crate::engine::layers::reasons::WhyHeld;
use crate::engine::layers::{Layers, Store};
use crate::engine::model::{ChordSegment, Function, KeyHypothesisId, KeySegment};
use crate::engine::parents::opens::Opens;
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
        let follow = |bass: Bass| Hypothesis { unit: ChordSegment { bass, ..hypothesis.unit }, ..hypothesis };
        self.hypotheses.extend(rivals.into_iter().map(follow));
        first..self.hypotheses.len() as u32
    }

    /// Returns the chord hypotheses that `add_with_rivals` added.
    pub fn ids_of(
        &self,
        added: std::ops::Range<u32>,
    ) -> impl Iterator<Item = PendingChordHypothesisId> + use<> {
        added.map(PendingId::new)
    }
}

/// What the search proposes at one slice, before the tests of evidence, in every layer:
/// hypotheses, each extending or opening after one held, and the new chord hypotheses that they read.
pub struct Pending {
    pub chord: Proposed<ChordSegment, u32>,
    pub key: Proposed<Function, PendingChordHypothesisId>,
    /// The hearings merged into each new segment proposed, by its key (see `merged`).
    pub merged: crate::engine::merged::PendingMerged,
    /// Why each hypothesis that begins a chord opens: those are the last in `key`, in the same order.
    opened: Vec<Opened>,
}

/// The rules that proposed the chord of a new reading, and why it opens.
pub type Opened = (Proposers, Opens);

impl Pending {
    pub fn new(chord: Proposed<ChordSegment, u32>, capacity: usize) -> Pending {
        let key = Proposed::with_capacity(capacity);
        Pending { chord, key, merged: Default::default(), opened: Vec::new() }
    }

    /// Adds a hypothesis that goes on with its chord. All of those come before the first that begins one.
    pub fn go_on(&mut self, hypothesis: PendingKeyHypothesis) {
        debug_assert!(self.opened.is_empty());
        self.key.add(hypothesis);
    }

    /// Adds a hypothesis that begins a chord, with why.
    pub fn open(&mut self, hypothesis: PendingKeyHypothesis, why: Opened) {
        self.key.add(hypothesis);
        self.opened.push(why);
    }

    /// Returns why each hypothesis opens, in their order, or `None` for one that goes on with its chord.
    pub fn why_opened(&self) -> impl Iterator<Item = Option<Opened>> + '_ {
        let going_on = self.key.hypotheses.len() - self.opened.len();
        std::iter::repeat_n(None, going_on).chain(self.opened.iter().copied().map(Some))
    }

    /// Returns the segment that a proposed hypothesis ends in, as the key layer reads it.
    pub fn segment(&self, hypothesis: &PendingKeyHypothesis) -> KeySegment {
        KeySegment { heard: self.chord.get(hypothesis.reads).unit, function: hypothesis.unit }
    }
}

/// Adds the kept hypotheses to the layers, with the pending chord hypotheses that they read,
/// in the order in which the hypotheses first read them, as each layer's ranking at the next slice.
/// Returns the hypotheses stored.
pub fn commit(
    layers: &mut Layers,
    chord: &Proposed<ChordSegment, u32>,
    kept: Kept<PendingKeyHypothesis, WhyHeld>,
) -> Vec<KeyHypothesisId> {
    layers.chord.begin_slice();
    layers.key.begin_slice();
    let mut stored = vec![HypothesisId::NONE; chord.hypotheses.len()];
    store_kept(layers, chord, &mut stored, kept)
}

/// Stores kept hypotheses, and each pending chord hypothesis that they read the first time one reads it.
fn store_kept(
    layers: &mut Layers,
    chord: &Proposed<ChordSegment, u32>,
    stored: &mut [HypothesisId<ChordSegment>],
    kept: Kept<PendingKeyHypothesis, WhyHeld>,
) -> Vec<KeyHypothesisId> {
    let first = layers.key.len() as u32;
    for &(hypothesis, why) in kept.iter() {
        let reads = store_once(&mut layers.chord, chord, stored, hypothesis.reads, |slice| slice);
        layers.key.push(hypothesis.reading(reads));
        layers.reasons.push(why);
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
    use crate::engine::decision::Decided;
    use crate::engine::model::{ChordHypothesis, Function};
    use crate::engine::search::evidence::Fits;
    use crate::engine::search::listener::{keys::NamedIn, merge::Stands, opening::InOpening};
    use crate::engine::test_layers::chord_segment;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    /// Three pending chord hypotheses, of C, F and G major, opening on slice 1 after nothing.
    fn chord_hypotheses() -> Vec<ChordHypothesis> {
        let chord_hypothesis = |root: &str| {
            let unit = chord_segment(Chord::new(tpc_from_name(root).unwrap(), Quality::Major));
            let none = HypothesisId::NONE;
            Hypothesis { parent: none, previous: none, reads: 1, unit }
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
        };
        let proposed = Proposed { hypotheses: chord_hypotheses() };
        let why = (((Fits::GoesOn, InOpening::Settled), NamedIn::InPlay), Stands::ForState);
        let kept: Decided<_, _, ()> = Decided::each(readers.iter().map(pending), |_| Ok(why));
        commit(&mut layers, &proposed, kept.kept);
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
}
