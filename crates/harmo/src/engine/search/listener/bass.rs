//! The bass of a chord in the search that holds a listener state. The bass names the inversion (Kostka, Payne
//! and Almén 2023, p. 43), but which note is the real bass "will depend on the context, taking into account such
//! factors as metric placement, duration, and register" (p. 134): where the lowest voice moves among the chord's
//! members, the reading is "chord X, bass C or E", an open question (p. 134; Caplin 2024, p. 60).
//!
//! So each member that may be the bass (`Bass::possible`) is an answer, held as a hypothesis of its own for as
//! long as the segment goes on, and counted as one reading with the others (`listener::reading`). Which answer a
//! hypothesis holds follows from the notes alone, never from where its segment began, so histories that leave
//! the same state stay alike after it. The bass rules no longer decide the bass: which answer is likelier is a
//! tendency, left to score (docs/design/listener-state.md, "What the model leaves to score"), and no answer costs
//! anything.

use crate::engine::bass::Bass;
use crate::engine::hypothesis::Hypothesis;
use crate::engine::model::ChordSegment;
use crate::pitch::Tpc;

/// Returns a segment that follows an answer, opened with the bass the rules decide on its first slice, which the
/// tests of its entry read as its bass.
pub fn opened(mut segment: ChordSegment) -> ChordSegment {
    segment.bass = Bass { follows_answer: true, decided: segment.bass.note, ..segment.bass };
    segment
}

/// Returns an extended chord hypothesis that follows an answer, with a copy for each member that has become
/// possible as the bass since the evidence `before`, each following that member. A hypothesis whose segment
/// had no answer yet gives way to the copies.
pub fn answers(
    hypothesis: Hypothesis<ChordSegment, u32>,
    before: &Bass,
) -> Vec<Hypothesis<ChordSegment, u32>> {
    let bass = hypothesis.unit.bass;
    let new = new_members(&hypothesis.unit, bass.possible & !before.possible);
    let follow = |note: Option<(i32, Tpc)>| {
        let unit = ChordSegment { bass: Bass { note, ..bass }, ..hypothesis.unit };
        Hypothesis { unit, ..hypothesis }
    };
    let kept = (bass.note.is_some() || new.is_empty()).then_some(bass.note);
    let is_other = |&(_, tpc): &(i32, Tpc)| bass.note.is_none_or(|(_, answer)| answer != tpc);
    kept.into_iter().chain(new.into_iter().filter(is_other).map(Some)).map(follow).collect()
}

/// Returns the notes of the members in `members`, as heard when each became possible as the bass.
fn new_members(segment: &ChordSegment, members: u8) -> Vec<(i32, Tpc)> {
    let midi = segment.bass.possible_midi;
    let is_new = |&(index, _): &(usize, Tpc)| members & (1 << index) != 0;
    segment.chord.members().enumerate().filter(is_new).map(|(index, tpc)| (midi[index] as i32, tpc)).collect()
}
