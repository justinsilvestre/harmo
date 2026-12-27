//! Where the notes stated the other chord of a change that an interpretation holds in play (`ChangeInPlay`), which keeps only
//! its bass and the pitch classes of its members. The rule that brought the change in is asked again at the slices heard since.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::layers::Layers;
use crate::engine::model::ChordHypothesisId;
use crate::rules::chord::condition::change::{ChordStated, stated_at};
use crate::score::slicing::Slice;

/// Returns the other chords that the notes have stated while the change that a chord hypothesis holds is in play, the first
/// at each slice that states one, from the latest slice back to the one where the change came into play. There are none where
/// it holds no change.
pub fn stated((layers, slices): (&Layers, &[Slice]), hypothesis: ChordHypothesisId) -> Vec<ChordStated> {
    let start = |id: ChordHypothesisId| layers.chord.get(id).unit.start;
    let has_change = |id: ChordHypothesisId| layers.chord.get(id).unit.listening.change.is_some();
    let before = |id: ChordHypothesisId| {
        let parent = layers.chord.get(id).parent;
        (parent != ChordHypothesisId::NONE && start(parent) == start(id) && has_change(parent))
            .then_some(parent)
    };
    let held = has_change(hypothesis).then_some(hypothesis);
    let stated = |id: ChordHypothesisId| {
        let (unit, index) = (&layers.chord.get(id).unit, layers.chord.get(id).reads as usize);
        let context = ChordSliceContext::at(slices, index, unit.chord, unit.start as usize == index);
        stated_at(&context, before(id).is_some())
    };
    std::iter::successors(held, |&id| before(id)).filter_map(stated).collect()
}
