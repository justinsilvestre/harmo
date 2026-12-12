//! The search that holds a listener state (`Config::listener_state`, docs/design/listener-state.md): after every
//! slice, the hypotheses that leave the same listener state are one. The best-scoring is held and the others are
//! kept as its pasts, each with how far below it it scored, so score picks which past a state follows but never
//! whether it is held. Before any key is held, the keys a history may hold are those whose scale holds the
//! notes heard, until a sign settles one.

pub mod alternative;
pub mod bass;
pub mod census;
pub mod chord;
pub mod chord_census;
pub mod chord_kind;
pub mod key_census;
pub mod keys;
pub mod merge;
pub mod opening;
pub mod reading;
pub mod state;
pub mod watch;

use crate::engine::merged::Merged;
use crate::engine::moment::Moment;
use crate::engine::search::audit::listener::ListenerRecord;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::play::KeysNow;
use crate::theory::key::Key;
use state::Memories;

/// The rule weights and parameters that the search holding a listener state sets, unless they are given otherwise,
/// where docs/design/listener-state.md finds a rule without a source or against its own:
/// - `key.absent_tonic` is off: no page says an area whose tonic chord never sounds is a tonicization, and a modulating
///   transition "ending on dominant harmony" of the new key (Caplin 2024, p. 588) suggests otherwise;
/// - the natural minor profile of `key.context_profile` is off (see its `natural_minor` parameter);
/// - `function.minor_scale` is on, adding the readings in minor that the vocabulary leaves out.
pub const RULE_OVERRIDES: &[(&str, f32)] =
    &[("key.absent_tonic", 0.0), ("key.context_profile.natural_minor", 0.0), ("function.minor_scale", 1.0)];

/// Holds one of the hypotheses not ruled out for each listener state they leave, best-scoring first, each with
/// the pasts merged into it and the keys in play in its state, given the keys that signs have settled the opening
/// reading on so far. Writes what it did to `record`, where given.
pub fn hold(
    pending: &Pending,
    moment: &Moment,
    (kept, settled): (Vec<PendingKeyHypothesis>, &mut Vec<Key>),
    record: Option<&mut ListenerRecord>,
) -> (Vec<PendingKeyHypothesis>, Vec<Vec<Merged>>, Vec<KeysNow>) {
    let mut memories = Memories::new(moment.layers, moment.slices);
    let proposed = kept.len();
    let stated: Vec<_> = kept.into_iter().map(|h| (h, memories.state(pending, &h))).collect();
    let watched = watch::is_on();
    let ids = |s: &[opening::Stated]| s.iter().map(|s| s.0).collect::<Vec<_>>();
    let before_opening = if watched { ids(&stated) } else { Vec::new() };
    let (stated, mut ruled) = opening::rule_out(stated, moment.slice(), settled);
    let after_opening = if watched { ids(&stated) } else { Vec::new() };
    watch::dropped(pending, moment, &before_opening, &after_opening, &|_| "opening key".into());
    let stated = match stated.is_empty() {
        true => stated,
        false => {
            let (kept, by_key) = keys::rule_out(pending, stated, (moment.slices, moment.index));
            ruled.by_key = by_key;
            kept
        }
    };
    if watched {
        watch::dropped(pending, moment, &after_opening, &ids(&stated), &|_| "key out of play".into());
    }
    let watched_states: Vec<(PendingKeyHypothesis, state::ListenerState)> =
        if watched { stated.iter().map(|s| (s.0, s.1.0)).collect() } else { Vec::new() };
    let mut record = record;
    if let Some(record) = record.as_mut() {
        record.record_stated(pending, &stated, (proposed, ruled));
    }
    let held = merge::by_state(pending, stated);
    if watched {
        watch_merge(pending, moment, &watched_states, &held);
    }
    if let Some(record) = record {
        let held: Vec<_> = held.iter().map(|h| (h.hypothesis.parent, h.state, h.score)).collect();
        record.record_held(&held);
    }
    census::report(pending, moment, &held, (proposed, ruled));
    key_census::report(pending, moment, &held);
    chord_census::report(pending, moment, &held);
    let keys = held.iter().map(|h| h.state.keys_now()).collect();
    let (kept, pasts) = held.into_iter().map(|h| (h.hypothesis, h.pasts)).unzip();
    (kept, pasts, keys)
}

/// Tells the probe's watch what merging by state did with each hypothesis stated.
fn watch_merge(
    pending: &Pending,
    moment: &Moment,
    stated: &[(PendingKeyHypothesis, state::ListenerState)],
    held: &[merge::Held],
) {
    let rank: std::collections::HashMap<&state::ListenerState, usize> =
        held.iter().enumerate().map(|(i, h)| (&h.state, i)).collect();
    let id = |h: &PendingKeyHypothesis| (h.parent, h.previous, h.reads, h.unit);
    let marked: Vec<(PendingKeyHypothesis, usize, bool)> = stated
        .iter()
        .map(|(h, s)| {
            let r = rank[s];
            (*h, r, id(&held[r].hypothesis) == id(h))
        })
        .collect();
    let scores: Vec<f32> = held.iter().map(|h| h.score).collect();
    let reads: Vec<PendingKeyHypothesis> = held.iter().map(|h| h.hypothesis).collect();
    watch::merged(pending, moment, &marked, &scores, &reads);
}
