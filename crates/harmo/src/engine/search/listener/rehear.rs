//! Rehearing a chord heard wrong (docs/design/listener-state.md, "Where the chord changes"): where the notes rule out
//! the chord a history holds, that history does not end with it. The listener hears the chord change there, in the
//! keys the history holds, whatever the tests that keep a chord from giving way would say while it could go on.

use crate::engine::model::ChordHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::search::pending::Pending;
use std::collections::{HashMap, HashSet};

/// Returns the chord hypotheses held whose chord the notes at the moment's slice rule out in every hypothesis that
/// carries it on: those whose histories can only go on with a new chord.
pub fn ruled_out(pending: &Pending, moment: &Moment) -> HashSet<ChordHypothesisId> {
    let mut goes_on: HashMap<ChordHypothesisId, bool> = HashMap::new();
    for hypothesis in &pending.chord.hypotheses {
        let segment = &hypothesis.unit;
        if segment.start as usize == moment.index {
            continue;
        }
        let heard = !segment.listening.unheard
            && super::chord::hear_segment(moment, segment, segment.listening).is_ok();
        *goes_on.entry(hypothesis.parent).or_insert(false) |= heard;
    }
    goes_on.into_iter().filter(|&(_, heard)| !heard).map(|(id, _)| id).collect()
}
