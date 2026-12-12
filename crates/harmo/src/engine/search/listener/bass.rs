//! The bass of a chord in the search that holds a listener state. The bass names the inversion (Kostka, Payne
//! and Almén 2023, p. 43), but which note is the real bass "will depend on the context, taking into account such
//! factors as metric placement, duration, and register" (p. 134): where the lowest voice moves among the chord's
//! members, the reading is "chord X, bass C or E", an open question (p. 134; Caplin 2024, p. 60).
//!
//! So each member that may be the bass (`Bass::possible`) is an answer, held as a hypothesis of its own for as
//! long as the segment goes on, and counted as one reading with the others (`listener::reading`). Which answer a
//! hypothesis holds follows from the notes alone, never from where its segment began, so histories that leave
//! the same state stay alike after it. The bass rules no longer decide the bass: they decide which answer ranks
//! first, as a tendency, and an answer other than theirs scores the weight of the rule that hears rival basses
//! below it.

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
/// had no answer yet gives way to the copies. Each is scored for how its answer stands against the
/// bass the rules decide, in place of how it stood before.
pub fn answers(
    hypothesis: Hypothesis<ChordSegment, u32>,
    before: &Bass,
) -> Vec<Hypothesis<ChordSegment, u32>> {
    let bass = hypothesis.unit.bass;
    let new = new_members(&hypothesis.unit, bass.possible & !before.possible);
    let base = hypothesis.score + cost(before.note, before.decided, bass.rival_cost);
    let follow = |note: Option<(i32, Tpc)>| {
        let unit = ChordSegment { bass: Bass { note, ..bass }, ..hypothesis.unit };
        Hypothesis { unit, score: base - cost(note, bass.decided, bass.rival_cost), ..hypothesis }
    };
    let kept = (bass.note.is_some() || new.is_empty()).then_some(bass.note);
    let is_other = |&(_, tpc): &(i32, Tpc)| bass.note.is_none_or(|(_, answer)| answer != tpc);
    kept.into_iter().chain(new.into_iter().filter(is_other).map(Some)).map(follow).collect()
}

/// Returns what holding `answer` costs where the rules decide `decided`.
fn cost(answer: Option<(i32, Tpc)>, decided: Option<(i32, Tpc)>, weight: f32) -> f32 {
    let spelling = |note: Option<(i32, Tpc)>| note.map(|(_, tpc)| tpc);
    if answer.is_some() && spelling(answer) != spelling(decided) { weight } else { 0.0 }
}

/// Returns the notes of the members in `members`, as heard when each became possible as the bass.
fn new_members(segment: &ChordSegment, members: u8) -> Vec<(i32, Tpc)> {
    let midi = segment.bass.possible_midi;
    let is_new = |&(index, _): &(usize, Tpc)| members & (1 << index) != 0;
    segment.chord.members().enumerate().filter(is_new).map(|(index, tpc)| (midi[index] as i32, tpc)).collect()
}
