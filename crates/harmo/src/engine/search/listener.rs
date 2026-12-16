//! The search that holds a listener state (`Config::listener_state`, docs/design/listener-state.md): after every
//! slice, the hypotheses that leave the same listener state are one. The first proposed is held and the others are
//! kept as its pasts. The search computes no score (`RuleSet::unscored`): what is held, merged and offered, and the
//! order of each, follow from the conditions and the order in which the hypotheses were proposed. Hypotheses that differ only in their answers to the state's open questions leave one
//! state, and each answer is carried beside the one held (`answers`). Before any key is held, the keys a history
//! may hold are those whose scale holds the notes heard, until a sign settles one.

pub mod alternative;
pub mod answers;
pub mod bass;
pub mod begin_census;
pub mod census;
pub mod chord;
pub mod chord_census;
pub mod chord_kind;
pub mod fires;
pub mod holding;
pub mod key_census;
pub mod keys;
pub mod merge;
pub mod opening;
pub mod reading;
pub mod state;
pub mod watch;

use crate::engine::moment::Moment;
use crate::engine::search::audit::listener::ListenerRecord;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::theory::key::Key;
use answers::Carried;
use holding::Holding;
use merge::Held;
use state::Memories;

/// The rule weights and parameters that the search holding a listener state sets, unless they are given otherwise,
/// where docs/design/listener-state.md finds a rule without a source or against its own:
/// - `key.absent_tonic` is off: no page says an area whose tonic chord never sounds is a tonicization, and a modulating
///   transition "ending on dominant harmony" of the new key (Caplin 2024, p. 588) suggests otherwise;
/// - the natural minor profile of `key.context_profile` is off (see its `natural_minor` parameter);
/// - `function.minor_scale` is on, adding the readings in minor that the vocabulary leaves out.
pub const RULE_OVERRIDES: &[(&str, f32)] =
    &[("key.absent_tonic", 0.0), ("key.context_profile.natural_minor", 0.0), ("function.minor_scale", 1.0)];

/// Holds one of the hypotheses not ruled out for each listener state they leave, in the order the states were first
/// proposed, each with the pasts merged into it and the keys in play in its state, and carries beside it the first
/// proposed hypothesis of each other answer to the state's open questions (`answers`), given the keys that signs have settled the
/// opening reading on so far and the answers carried at the slice before. Writes what it did to `record`, where
/// given.
pub fn hold(
    pending: &Pending,
    moment: &Moment,
    (kept, settled, carried): (Vec<PendingKeyHypothesis>, &mut Vec<Key>, &Carried),
    record: Option<&mut ListenerRecord>,
) -> Holding {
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
            let (kept, by_key) = keys::rule_out(pending, stated, moment);
            ruled.by_key = by_key;
            kept
        }
    };
    if watched {
        watch::dropped(pending, moment, &after_opening, &ids(&stated), &|_| "key out of play".into());
    }
    let mut stated = stated;
    fires::report_kept(pending, moment, &stated);
    ruled.named_anew = answers::name_in_keys_brought_in(pending, &mut memories, &mut stated);
    fires::report_named_anew(pending, moment, &stated, ruled.named_anew);
    fires::report_key_set(pending, moment, &stated);
    let watched_states: Vec<(PendingKeyHypothesis, state::ListenerState)> =
        if watched { stated.iter().map(|s| (s.0, s.1.0)).collect() } else { Vec::new() };
    let mut record = record;
    if let Some(record) = record.as_mut() {
        record.record_stated(pending, &stated, (proposed, ruled));
    }
    let held = merge::by_state(pending, stated.clone());
    let again = begin_census::count_again(pending, moment, &stated, &held);
    if watched {
        watch_merge(pending, moment, &watched_states, &held);
    }
    let mut carried_pasts = answers::carried_pasts_of(pending, &stated, (&held, carried));
    let (held, beside) = answers::carry(held);
    if let Some(record) = record {
        let as_record = |h: &Held| (h.hypothesis.parent, h.state, h.score);
        record.record_held(&held.iter().map(as_record).collect::<Vec<_>>());
        let carried: Vec<_> = beside.iter().map(|(at, h)| (as_record(h), *at)).collect();
        record.record_answers(&carried);
    }
    census::report(pending, moment, &held, (proposed, ruled));
    begin_census::report(pending, moment, &held, again);
    key_census::report(pending, moment, &held);
    chord_census::report(pending, moment, &held);
    let states = held.len();
    let scores: Vec<f32> = held.iter().map(|h| h.score).collect();
    let below = beside.iter().map(|(at, h)| (*at, scores[*at] - h.score)).collect();
    let mut holding = Holding { states, beside: below, ..Holding::default() };
    for h in held.into_iter().chain(beside.into_iter().map(|(_, h)| h)) {
        holding.keys.push(h.state.keys_now());
        holding.kept.push(h.hypothesis);
        holding.answers_before.push(carried_pasts.remove(&merge::identity(&h.state)).unwrap_or_default());
        holding.pasts.push(h.pasts);
    }
    if holding.kept.is_empty() && !settled.is_empty() {
        begin_again(moment, settled);
    }
    holding
}

/// Clears the keys that signs settled the opening reading on, where every history has left: the search then begins
/// again as at the opening, and the opening reading it begins with has heard no sign. A sign settles the opening
/// reading for every history because "a sign is heard in the notes" (docs/design/listener-state.md, "The key at
/// the opening"); the histories that heard it have all left, and Temperley's elimination model "undoes" a step that
/// would eliminate every key (2001, p. 169), so the keys it settled do not rule the new opening readings out.
fn begin_again(moment: &Moment, settled: &mut Vec<Key>) {
    if fires::is_on() {
        let at = moment.slice().start;
        fires::print("settled_cleared", at, at, None);
    }
    settled.clear();
}

/// Tells the probe's watch what merging by state did with each hypothesis stated.
fn watch_merge(
    pending: &Pending,
    moment: &Moment,
    stated: &[(PendingKeyHypothesis, state::ListenerState)],
    held: &[merge::Held],
) {
    let rank: std::collections::HashMap<state::ListenerState, usize> =
        held.iter().enumerate().map(|(i, h)| (merge::identity(&h.state), i)).collect();
    let id = |h: &PendingKeyHypothesis| (h.parent, h.previous, h.reads, h.unit);
    let marked: Vec<(PendingKeyHypothesis, usize, bool)> = stated
        .iter()
        .map(|(h, s)| {
            let r = rank[&merge::identity(s)];
            (*h, r, id(&held[r].hypothesis) == id(h))
        })
        .collect();
    let scores: Vec<f32> = held.iter().map(|h| h.score).collect();
    let reads: Vec<PendingKeyHypothesis> = held.iter().map(|h| h.hypothesis).collect();
    watch::merged(pending, moment, &marked, &scores, &reads);
}
