//! The key held where no chord is heard (docs/design/listener-state.md, "The key held", decision 45): the
//! histories do not lose their keys because no chord fits the notes after them. Where every history would end at a
//! slice, each holds its key and what it remembers through the slice, with no chord heard. At the next slice the
//! search begins again as at the opening, and a held history goes on only by a reading the search begun again opens
//! there, in its place (`join`).

use super::opening::Stated;
use crate::engine::bass::Bass;
use crate::engine::chord::listening::ChordListening;
use crate::engine::hypothesis::Hypothesis;
use crate::engine::model::{ChordHypothesisId, ChordSegment, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::theory::label::Label;
use std::collections::{HashMap, HashSet};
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

/// Returns the readings that the search begun again beside the histories held through the slice before opens at
/// the moment's slice, where a held history opens a new chord after it (`Exits::of`), before the tests of its
/// opening key: the chord, its bass and the key it is named in. Empty elsewhere.
pub fn begun_again(pending: &Pending, moment: &Moment, stated: &[Stated]) -> HashSet<Label> {
    if !stated.iter().any(|s| after_held(moment, s)) {
        return HashSet::new();
    }
    stated
        .iter()
        .filter(|s| s.0.parent == KeyHypothesisId::NONE)
        .map(|s| pending.segment(&s.0).label())
        .collect()
}

/// Joins the histories held through the slice before to the search begun again beside them (`begun_again`): a
/// held history goes on only by a reading that the search begun again opens as well, and then it is that reading,
/// with the history's past and the keys it holds, in place of the opening reading of the search begun again. A held
/// history by which the search begun again opens no reading ends there; the opening readings that no held history
/// takes go on as the search begun again.
pub fn join(
    pending: &Pending,
    moment: &Moment,
    stated: Vec<Stated>,
    begun_again: &HashSet<Label>,
) -> Vec<Stated> {
    if begun_again.is_empty() && !stated.iter().any(|s| after_held(moment, s)) {
        return stated;
    }
    let reading = |s: &Stated| pending.segment(&s.0).label();
    let held = |s: &Stated| after_held(moment, s);
    let joined: HashSet<Label> =
        stated.iter().filter(|s| held(s) && begun_again.contains(&reading(s))).map(reading).collect();
    let kept: Vec<Stated> = stated
        .into_iter()
        .filter(|s| match (held(s), s.0.parent == KeyHypothesisId::NONE) {
            (true, _) => joined.contains(&reading(s)),
            (_, true) => !joined.contains(&reading(s)),
            _ => true,
        })
        .collect();
    if super::fires::is_on() {
        let at = moment.slice().start;
        for s in kept.iter().filter(|s| held(s)) {
            super::fires::print("key_joined", at, at, Some(s.1.0.play.established));
        }
    }
    kept
}

/// Reports whether a hypothesis opens after a history that held its key through the slice before (`carry`).
fn after_held(moment: &Moment, s: &Stated) -> bool {
    s.0.parent != KeyHypothesisId::NONE && {
        let parent = moment.layers.key.get(s.0.parent);
        moment.layers.chord.get(parent.reads).unit.listening.unheard
    }
}
