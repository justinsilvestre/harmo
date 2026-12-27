//! The listener state the search holds (docs/design/listener-state.md): after every
//! slice, the hypotheses that leave the same listener state are one. The first proposed is held and the others are
//! kept as its pasts. The search computes no score: what is held, merged and offered, and the
//! order of each, follow from the conditions and the order in which the hypotheses were proposed. Hypotheses that differ only in their answers to the state's open questions leave one
//! state, and each answer is carried beside the one held (`answers`). Before any key is held, the keys a history
//! may hold are those whose scale holds the notes heard, until a sign settles one.

pub mod allowances;
pub mod answers;
pub mod bass;
pub mod begin_census;
pub mod census;
pub mod chord;
pub mod chord_census;
pub mod chord_kind;
pub mod fires;
pub mod given_up;
pub mod holding;
pub mod key_census;
pub mod keys;
pub mod merge;
pub mod opening;
pub mod order;
pub mod reading;
pub mod rehear;
pub mod state;
pub mod trace;
pub mod watch;

use crate::engine::decision::Kept;
use crate::engine::moment::Moment;
use crate::engine::search::audit::listener::ListenerRecord;
use crate::engine::search::evidence::Fits;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use given_up::KeysHeard;
use holding::Holding;
use merge::Stands;
use opening::OpeningTests;
use state::Memories;

/// Where the search holds one hypothesis per state.
pub const HOLD_CODE: &str = concat!(file!(), ":", line!());

/// Holds one of the hypotheses not ruled out for each listener state they leave, in the order the states were first
/// proposed, each with the pasts merged into it and the keys in play in its state, and carries beside it the first
/// proposed hypothesis of each other answer to the state's open questions (`answers`), given what every history has heard
/// of the keys so far (`given_up`) and the order in which to take the hypotheses (`order`), which decides
/// nothing held or offered. Writes what it did to `record`, where given.
pub fn hold(
    pending: &Pending,
    moment: &Moment,
    (kept, keys_heard): (Kept<PendingKeyHypothesis, Fits>, &mut KeysHeard),
    (record, order): (Option<&mut ListenerRecord>, order::Order),
) -> Holding {
    let mut memories = Memories::new(moment.layers, moment.slices);
    let proposed = kept.len();
    let at = (moment.slices, moment.index);
    let stated = kept.map(|h| {
        let state = memories.state(pending, &h);
        (h, state)
    });
    let tests = OpeningTests::at(&stated, at, &mut keys_heard.settled, |(h, _)| {
        opening::sign_heard(pending, &mut memories, h)
    });
    let mut opening = tests.rule_out(stated);
    trace::dropped(pending, moment, &opening.left_out, |stated| tests.all_dropping(stated));
    trace::opening_out(moment, &opening.left_out);
    watch::dropped(pending, moment, opening.left_out.iter().map(|(s, _)| (&s.0, "opening key".into())));
    let mut ruled = opening::RuledOut::by_opening(&opening.left_out, tests.set_aside);
    keys_heard.give_up(opening.kept.as_mut_slice(), at);
    let by_key = keys::rule_out(pending, opening.kept, moment);
    trace::dropped(pending, moment, &by_key.left_out, |stated| keys::all_dropping(pending, moment, stated));
    watch::dropped(pending, moment, by_key.left_out.iter().map(|(s, _)| (&s.0, "key out of play".into())));
    ruled.by_key = by_key.left_out.len();
    let mut stated = by_key.kept;
    fires::report_kept(pending, moment, &stated);
    let named = stated.len();
    answers::name_in_keys_brought_in(pending, &mut memories, &mut stated);
    ruled.named_anew = stated.len() - named;
    fires::report_named_anew(pending, moment, &stated);
    fires::report_key_set(pending, moment, &stated);
    let mut record = record;
    if let Some(record) = record.as_mut() {
        record.record_stated(pending, &stated, (proposed, ruled));
    }
    let (mut held, merged) = merge::by_state(pending, &stated, (order, moment.index));
    let every: Vec<&merge::Held> = held.iter().map(|(h, _)| h).collect();
    let again = begin_census::count_again(pending, moment, &stated, &every);
    if watch::is_on() || trace::is_on() {
        watch_merge(pending, moment, &stated, &every);
    }
    held.as_mut_slice().sort_by_key(|(_, why)| *why != Stands::ForState);
    trace::held((pending, &mut memories), moment, &stated, (&held, &merged));
    if let Some(record) = record {
        record.record_held(&held);
    }
    let for_states: Vec<&merge::Held> =
        held.iter().filter(|(_, why)| *why == Stands::ForState).map(|(h, _)| h).collect();
    census::report(pending, moment, &for_states, (proposed, ruled));
    begin_census::report(pending, moment, &for_states, again);
    key_census::report(pending, moment, &for_states);
    chord_census::report(pending, moment, &for_states);
    let states = for_states.len();
    let (mut keys, mut pasts) = (Vec::with_capacity(held.len()), Vec::with_capacity(held.len()));
    let held = held.with_reasons(|h, stands| (stated.as_slice()[h.stated].1, stands));
    let kept = held.map(|h| {
        keys.push(h.state.keys_now());
        pasts.push(merge::with_opening(pending, &h.hypothesis, h.pasts));
        h.hypothesis
    });
    Holding { kept, pasts, keys, states, by_opening: opening.left_out, by_key: by_key.left_out }
}

/// Tells the probe's watch what merging by state did with each hypothesis stated.
fn watch_merge(pending: &Pending, moment: &Moment, stated: &keys::Named, held: &[&merge::Held]) {
    let rank: std::collections::HashMap<state::ListenerState, usize> =
        held.iter().enumerate().map(|(i, h)| (merge::identity(&h.state), i)).collect();
    let id = |h: &PendingKeyHypothesis| (h.parent, h.previous, h.reads, h.unit);
    let marked: Vec<(PendingKeyHypothesis, usize, bool)> = stated
        .iter()
        .map(|((h, (s, _)), _)| {
            let r = rank[&merge::identity(s)];
            (*h, r, id(&held[r].hypothesis) == id(h))
        })
        .collect();
    let reads: Vec<PendingKeyHypothesis> = held.iter().map(|h| h.hypothesis).collect();
    watch::merged(pending, moment, &marked, &reads);
}

#[cfg(test)]
mod tests {
    use super::opening::{OutOfOpening, Stated};
    use super::*;
    use crate::engine::decision::Reason;
    use crate::engine::decision::switch::without;
    use crate::engine::model::KeyHypothesisId;
    use crate::engine::ruleset::RuleSet;
    use crate::engine::search::evidence::hold_by_evidence;
    use crate::engine::search::fixture::{at_each_slice, proposed};
    use std::collections::BTreeSet;

    fn id(h: &PendingKeyHypothesis) -> impl PartialEq + use<> {
        (h.parent, h.previous, h.reads, h.unit)
    }

    /// The interpretations that come to the tests of their keys at a slice.
    fn stated(moment: &Moment, held: &[KeyHypothesisId], rules: &RuleSet) -> (Pending, Kept<Stated, Fits>) {
        let mut pending = proposed(moment, held, rules);
        let ruled = chord::hear_all(&mut pending, moment);
        let kept = hold_by_evidence(&mut pending, moment, &ruled).kept;
        let mut memories = Memories::new(moment.layers, moment.slices);
        let stated = kept.map(|h| (h, memories.state(&pending, &h)));
        (pending, stated)
    }

    /// Checks each hypothesis that a step left out: the reason given is the first of `all`, and without its rule the
    /// step, run again, keeps it or leaves it out for the next. Returns the rules met.
    fn check<D: Copy + Reason + PartialEq + std::fmt::Debug>(
        left_out: &[(Stated, D)],
        all: impl Fn(&Stated) -> Vec<D>,
        again: impl Fn() -> Vec<(Stated, D)>,
    ) -> BTreeSet<&'static str> {
        let rules: BTreeSet<&'static str> = left_out.iter().map(|(_, why)| why.rule()).collect();
        for rule in &rules {
            let again = without(rule, &again);
            for (stated, why) in left_out.iter().filter(|(_, why)| why.rule() == *rule) {
                let every = all(stated);
                assert_eq!(every.first(), Some(why));
                let found = again.iter().find(|(s, _)| id(&s.0) == id(&stated.0)).map(|(_, why)| *why);
                assert_eq!(found, every.get(1).copied(), "without {rule}");
            }
        }
        rules
    }

    #[test]
    fn a_key_dropped_goes_on_without_the_rule_named_or_is_dropped_by_the_next_reason_given() {
        let mut heard = KeysHeard::default();
        let mut met = BTreeSet::new();
        at_each_slice(|moment, held, rules| {
            if moment.index == 0 {
                heard = KeysHeard::default();
            }
            let at = (moment.slices, moment.index);
            let (pending, before) = stated(moment, held, rules);
            let settled = heard.settled.clone();
            let sign_heard = |(h, _): &Stated| {
                opening::sign_heard(&pending, &mut Memories::new(moment.layers, moment.slices), h)
            };
            let tests = OpeningTests::at(&before, at, &mut heard.settled, sign_heard);
            let mut opening = tests.rule_out(before);
            let run = || -> Vec<(Stated, OutOfOpening)> {
                let mut settled = settled.clone();
                let before = stated(moment, held, rules).1;
                OpeningTests::at(&before, at, &mut settled, sign_heard).rule_out(before).left_out
            };
            met.extend(check(&opening.left_out, |stated| tests.all_dropping(stated), run));
            heard.give_up(opening.kept.as_mut_slice(), at);
            let again = || opening.kept.clone();
            let out = keys::rule_out(&pending, again(), moment).left_out;
            let every = |stated: &Stated| keys::all_dropping(&pending, moment, stated);
            met.extend(check(&out, every, || keys::rule_out(&pending, again(), moment).left_out));
        });
        assert!(met.len() >= 3, "too few rules met: {met:?}");
    }
}
