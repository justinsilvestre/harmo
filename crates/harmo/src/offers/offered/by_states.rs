//! The readings offered for a moment in the search that holds a listener state (docs/design/listener-state.md).
//!
//! Every reading of the moment that a state held by the report point gives it, or that a past kept beside a state
//! gives it where the notes heard bear it out (`OfferPool::heard`), is offered, each open question answered both
//! ways (decision 1; `answers`). The search holds a reading only while the notes have not contradicted it, so
//! an unsettled reading is offered as what it is: its options while the notes heard by the report point have not
//! told them apart, and only what is left once they have. No count, margin or score decides what is offered or its
//! order: the list follows the fixed order of the pool, states first in the order they were proposed, then pasts in
//! the order they were stored ("What the model leaves to score").

pub mod answers;
pub mod unsettled;

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::filter::{Candidate, lacks_identifying_member};
use crate::offers::offer::pool::OfferPool;
use crate::theory::label::Label;
use answers::open_answers;

/// A reading offered, with its holder and the step of the offering that added it.
pub type Sourced = (KeyHypothesisId, Label, &'static str);

/// Returns the readings that the states and pasts of `pool` give the moment heard, in the pool's order, each
/// followed by the other answers to the open questions it holds. The questions are those of a state that holds the
/// reading, where one does. An answer that a state carries or a past gives is offered there instead, with its own
/// holder (`search::listener::answers`).
pub fn offered_by_states(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> Vec<Sourced> {
    let mut offered: Vec<Sourced> = Vec::new();
    let held = held_readings(heard, pool, config);
    let mut answering: FastHashMap<Label, KeyHypothesisId> = FastHashMap::default();
    for &(holder, label, _) in held.iter().filter(|(_, _, source)| *source == "held") {
        answering.entry(label).or_insert(holder);
    }
    for &(holder, label, source) in &held {
        if !is_new(&offered, &label) {
            continue;
        }
        offered.push((holder, label, source));
        let holder = answering.get(&label).copied().unwrap_or(holder);
        for (answer, source) in open_answers(heard, config, (holder, label)) {
            if is_new(&offered, &answer) && is_new(&held, &answer) {
                offered.push((holder, answer, source));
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
        if !lacks_identifying_member(heard, config.offer_filter, &candidate) {
            held.push((hypothesis, label, if pool.is_merged(hypothesis) { "past" } else { "held" }));
        }
    }
    held
}

fn is_new(offered: &[Sourced], label: &Label) -> bool {
    !offered.iter().any(|(_, seen, _)| seen == label)
}
