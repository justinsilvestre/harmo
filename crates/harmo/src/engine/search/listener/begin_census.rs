//! A count of the states and pasts that differ only in where the chord held began, printed after each slice with
//! `HARMO_LISTENER_TRACE` set, as a line `begin slice=...`:
//! - `again`: hypotheses held whose segment begins the chord of the segment before it again, in the same key and
//!   function (`again_key`: in another);
//! - `apart`: hypotheses held that some other held state would equal but for where the chord began, as what the
//!   state reads from it (the members heard, the notes outside the chord, the bass held under it);
//! - `pasts`, `past_begin`: the pasts kept, and those whose last chord is the chord of the held hypothesis's own
//!   past, named alike, begun at another slice;
//! - `lost`: hypotheses merged into one held from the same hypothesis at the slice before, whose difference (one
//!   beginning its chord again where the other goes on with it) no past records.

use super::keys::{Named, WhyNamed};
use super::merge::{Held, identity};
use super::opening::Stated;
use super::state::ListenerState;
use crate::engine::chord::listening::ChordListening;
use crate::engine::layers::Layers;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::moment::Moment;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use std::collections::{HashMap, HashSet};

/// Counts, from the hypotheses stated and those held for their states with every answer, the hypotheses that
/// begin their chord again and those whose difference no past records: `again`, `again_key` and `lost`.
pub fn count_again(pending: &Pending, moment: &Moment, stated: &Named, held: &[&Held]) -> [usize; 3] {
    if std::env::var_os("HARMO_LISTENER_TRACE").is_none() {
        return [0; 3];
    }
    let layers = moment.layers;
    let segments: Vec<KeySegment> = held.iter().map(|h| pending.segment(&h.hypothesis)).collect();
    let before = |h: &Held| {
        (h.hypothesis.previous != KeyHypothesisId::NONE).then(|| layers.segment(h.hypothesis.previous))
    };
    let (mut again, mut again_key) = (0, 0);
    for (h, segment) in held.iter().zip(&segments) {
        let opens = h.hypothesis.parent == h.hypothesis.previous;
        match before(h) {
            Some(b) if opens && b.heard.chord == segment.heard.chord && b.function == segment.function => {
                again += 1
            }
            Some(b) if opens && b.heard.chord == segment.heard.chord => again_key += 1,
            _ => {}
        }
    }
    [again, again_key, lost(stated, held)]
}

/// Prints the count for the slice, from the states held after their answers are carried beside them, and what
/// `count_again` found.
pub fn report(pending: &Pending, moment: &Moment, held: &[&Held], [again, again_key, lost]: [usize; 3]) {
    if std::env::var_os("HARMO_LISTENER_TRACE").is_none() {
        return;
    }
    let layers = moment.layers;
    let segments: Vec<KeySegment> = held.iter().map(|h| pending.segment(&h.hypothesis)).collect();
    let mut starts: HashMap<ListenerState, HashSet<u32>> = HashMap::new();
    for (h, segment) in held.iter().zip(&segments) {
        starts.entry(start_blind(&h.state)).or_default().insert(segment.heard.start);
    }
    let apart: usize = starts.values().map(|s| s.len() - 1).sum();
    let pasts: usize = held.iter().map(|h| h.pasts.len()).sum();
    let past_begin: usize = held.iter().map(|h| begun_elsewhere(layers, h)).sum();
    eprintln!(
        "begin slice={} held={} again={again} again_key={again_key} apart={apart} pasts={pasts} \
         past_begin={past_begin} lost={lost}",
        moment.index,
        held.len()
    );
}

/// Returns the state with what it reads from where the chord began left out.
fn start_blind(state: &ListenerState) -> ListenerState {
    let state = identity(&state.without_answers());
    ListenerState { members_heard: 0, listening: ChordListening::default(), held_bass: None, ..state }
}

/// Counts the pasts of a held hypothesis whose last chord is the chord its own past ends in, named alike, begun
/// at another slice.
fn begun_elsewhere(layers: &Layers, h: &Held) -> usize {
    if h.hypothesis.parent == KeyHypothesisId::NONE {
        return 0;
    }
    let own = layers.segment(h.hypothesis.parent);
    let differs = |past: KeyHypothesisId| {
        let segment = layers.segment(past);
        segment.reading() == own.reading() && segment.heard.start != own.heard.start
    };
    h.pasts.iter().filter(|past| differs(**past)).count()
}

/// Counts the hypotheses stated and merged into a held one that grew from the same hypothesis.
fn lost(stated: &Named, held: &[&Held]) -> usize {
    let parents: HashMap<ListenerState, (KeyHypothesisId, _)> =
        held.iter().map(|h| (identity(&h.state), (h.hypothesis.parent, h.hypothesis))).collect();
    let is_lost = |((h, (state, _)), _): &&(Stated, WhyNamed)| {
        parents.get(&identity(state)).is_some_and(|&(parent, kept)| {
            parent != KeyHypothesisId::NONE && parent == h.parent && !same(&kept, h)
        })
    };
    stated.iter().filter(is_lost).count()
}

fn same(a: &PendingKeyHypothesis, b: &PendingKeyHypothesis) -> bool {
    (a.parent, a.previous, a.reads, a.unit) == (b.parent, b.previous, b.reads, b.unit)
}
