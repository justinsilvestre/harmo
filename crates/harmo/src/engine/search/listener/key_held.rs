//! The key held where no chord is heard (docs/design/listener-state.md, "The key held", decision 45): the
//! histories do not lose their keys because no chord fits the notes after them. Where every history would end at a
//! slice, each holds its key and what it remembers through the slice, with no chord heard, and goes on after it in
//! the keys it holds, by a new chord, instead of the search beginning again as at the opening.

use crate::engine::bass::Bass;
use crate::engine::chord::listening::ChordListening;
use crate::engine::hypothesis::Hypothesis;
use crate::engine::model::{ChordHypothesisId, ChordSegment, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use std::collections::HashMap;
use std::ops::Range;

/// Returns the hypotheses in which the histories held, every one of which would end at the moment's slice, hold
/// their keys through it with no chord heard. Each opens a segment at the slice that carries the chord the history
/// held, marked unheard, so that the segment before ends where it was last heard and nothing is offered from the
/// slice.
pub fn carry(
    pending: &mut Pending,
    moment: &Moment,
    histories: &[KeyHypothesisId],
) -> Vec<PendingKeyHypothesis> {
    let mut opened: HashMap<ChordHypothesisId, Range<u32>> = HashMap::new();
    let mut carried = Vec::new();
    for &history in histories {
        let hypothesis = *moment.layers.key.get(history);
        let parent = hypothesis.reads;
        let reads = opened.entry(parent).or_insert_with(|| {
            let held = moment.layers.chord.get(parent).unit;
            let unit = ChordSegment {
                start: moment.index as u32,
                duration: moment.slice().duration,
                members_heard: 0,
                held_bass: None,
                listening: ChordListening { unheard: true, ..ChordListening::default() },
                ..held
            };
            let chord = Hypothesis { parent, previous: parent, reads: moment.index as u32, unit };
            pending.chord.add_with_rivals(chord, &Bass::default())
        });
        for reads in pending.chord.ids_of(reads.clone()) {
            let unit = hypothesis.unit;
            let added = Hypothesis { parent: history, previous: history, reads, unit };
            pending.key.add(added);
            carried.push(added);
        }
        if super::fires::is_on() {
            let at = moment.slice().start;
            super::fires::print("key_held", at, at, Some(hypothesis.unit.key));
        }
    }
    carried
}
