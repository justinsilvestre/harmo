//! The search that holds a listener state (`Config::listener_state`, docs/design/listener-state.md): after every
//! slice, the hypotheses that leave the same listener state are one. The best-scoring is held and the others are
//! kept as its pasts, each with how far below it it scored, so score picks which past a state follows but never
//! whether it is held. Before any key is held, the keys a history may hold are those whose scale holds the
//! notes heard, until a sign settles one.

pub mod census;
pub mod chord;
pub mod merge;
pub mod opening;
pub mod reading;
pub mod state;

use crate::engine::merged::Merged;
use crate::engine::moment::Moment;
use crate::engine::search::audit::listener::ListenerRecord;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::theory::key::Key;
use state::Memories;

/// Holds one of the hypotheses not ruled out for each listener state they leave, best-scoring first, each with
/// the pasts merged into it, given the keys that signs have settled the opening reading on so far. Writes what it
/// did to `record`, where given.
pub fn hold(
    pending: &Pending,
    moment: &Moment,
    (kept, settled): (Vec<PendingKeyHypothesis>, &mut Vec<Key>),
    record: Option<&mut ListenerRecord>,
) -> (Vec<PendingKeyHypothesis>, Vec<Vec<Merged>>) {
    let mut memories = Memories::new(moment.layers, moment.slices);
    let proposed = kept.len();
    let stated: Vec<_> = kept.into_iter().map(|h| (h, memories.state(pending, &h))).collect();
    let (stated, ruled) = opening::rule_out(stated, moment.slice(), settled);
    let mut record = record;
    if let Some(record) = record.as_mut() {
        record.record_stated(pending, &stated, (proposed, ruled));
    }
    let held = merge::by_state(pending, stated);
    if let Some(record) = record {
        let held: Vec<_> = held.iter().map(|h| (h.hypothesis.parent, h.state, h.score)).collect();
        record.record_held(&held);
    }
    census::report(pending, moment, &held, (proposed, ruled));
    held.into_iter().map(|h| (h.hypothesis, h.pasts)).unzip()
}
