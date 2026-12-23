//! The readings offered for a moment in the search (docs/design/listener-state.md).
//!
//! Every reading of the moment that a state held at its slice gives it, on a way the music went on to a state held
//! at the report point where the notes heard bear it out (`OfferPool::for_offers`, decision 31), is offered, each open
//! question answered both ways (decision 1; `answers`). The search holds a reading only while the notes have not contradicted it, so
//! an unsettled reading is offered as what it is: its options while the notes heard by the report point have not
//! told them apart, and only what is left once they have. No count, margin or score decides what is chosen here: the
//! list follows the fixed order of the pool, the states held at the moment's slice in the order they were stored
//! ("What the model leaves unranked"). `offers::order` puts it in order once chosen, and `offers::order::cost` then leaves out the
//! readings too costly to believe.

pub mod answers;
pub mod unsettled;

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::filter::{Candidate, lacks_identifying_member, lacks_identifying_member_heard};
use crate::offers::offer::pool::OfferPool;
use crate::theory::label::Label;
use answers::open_answers;

/// The readings offered of a moment.
pub const BY_STATES_CODE: &str = concat!(file!(), ":", line!());

/// A reading offered, with its holder and the step of the offering that added it.
pub type Sourced = (KeyHypothesisId, Label, &'static str);

/// A reading offered, with every hypothesis it is offered from, in no order that decides anything, and the step of
/// the offering that added it: for a reading held, each hypothesis that holds it; for another answer to an open
/// question, each that holds a reading it answers.
pub type Given = (Vec<KeyHypothesisId>, Label, &'static str);

/// Returns the readings that the states and pasts of `pool` give the moment heard, in the pool's order, each
/// followed by the other answers to the open questions it holds, in every history that holds it alike: which of the
/// histories that leave one state is held for it decides nothing (principle 5). An answer that a state carries or
/// a past gives is offered there instead, with its own holder (`search::listener::answers`).
pub fn offered_by_states(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Sourced> {
    let given = given_by_states(heard, pool, config);
    given.into_iter().map(|(givers, label, source)| (givers[0], label, source)).collect()
}

/// Returns what `offered_by_states` returns, each reading with every hypothesis it is offered from.
pub fn given_by_states(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Given> {
    let mut offered: Vec<Given> = Vec::new();
    let held = held_readings(heard, pool, config);
    let mut holders: FastHashMap<Label, Vec<KeyHypothesisId>> = FastHashMap::default();
    for &(holder, label, _) in &held {
        holders.entry(label).or_default().push(holder);
    }
    for &(_, label, source) in &held {
        if !is_new(&offered, &label) {
            continue;
        }
        offered.push((holders[&label].clone(), label, source));
        for &holder in &holders[&label] {
            for (answer, source) in open_answers(heard, (config, pool), (holder, label)) {
                if !is_new(&held, &answer) {
                    continue;
                }
                match offered.iter_mut().find(|(_, seen, _)| *seen == answer) {
                    Some((givers, _, _)) if !givers.contains(&holder) => givers.push(holder),
                    Some(_) => {}
                    None => offered.push((vec![holder], answer, source)),
                }
            }
        }
    }
    offered
}

/// Returns the readings of the moment that the hypotheses of the pool hold, in the pool's order, once for each
/// hypothesis that holds it, leaving out a seventh chord not yet in play (`lacks_identifying_member`).
fn held_readings(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Sourced> {
    let mut held: Vec<Sourced> = Vec::new();
    for (hypothesis, label) in pool.read_hypotheses() {
        let Some(label) = label else { continue };
        let candidate = Candidate { hypothesis, label: &label, at: heard.now() };
        let lacks = match pool.members_heard(hypothesis, label) {
            Some(along) => {
                !along.is_empty()
                    && along.iter().all(|&m| lacks_identifying_member_heard(config.offer_filter, &label, m))
            }
            None => lacks_identifying_member(heard, config.offer_filter, &candidate),
        };
        crate::engine::search::listener::trace::offer_lacks(heard.now(), label, lacks);
        if !lacks {
            held.push((hypothesis, label, "held"));
        }
    }
    held
}

fn is_new<T>(offered: &[(T, Label, &'static str)], label: &Label) -> bool {
    !offered.iter().any(|(_, seen, _)| seen == label)
}
