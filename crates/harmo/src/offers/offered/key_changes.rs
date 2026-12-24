//! The key changes that the readings offered hear, each offered once with the places where the new key may begin.
//!
//! Where the music turns to another key over several chords, each history hears the change at one of them, and which history the
//! search stored has no musical meaning. So every history that leads to a reading offered may hear a turn (`turns`). Those that
//! come to the same state in the new key within two bars hear one change (`joined`), whose range goes from the first chord on
//! which it may begin to the last. A new key that every history leaves again for the old one within two bars is no key change
//! but a tonicization, in which "a change of tonic has not taken place" (Kostka, Payne and Almén 2023, p. 256).

pub mod heard;

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::by_states::Given;
use crate::offers::offered::holders::offered_given;
use crate::offers::told::histories_before;
use crate::theory::key::Key;

/// A turn to another key that histories of the readings offered at a moment hear there.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub from: Key,
    pub to: Key,
    /// The slice of the moment.
    pub at: usize,
    /// The slices, from the moment on, at which histories turned that are in the same state two bars later.
    pub together: Vec<usize>,
    /// The places, in the order offered, of the readings that hear it.
    pub hearers: Vec<usize>,
    /// The last hypothesis in the old key, and the first in the new one, of a history that hears it.
    pub through: (KeyHypothesisId, KeyHypothesisId),
}

/// A key change offered, with the slices between which the new key may begin.
#[derive(Clone, Debug, PartialEq)]
pub struct OfferedKeyChange {
    pub first: usize,
    pub last: usize,
    /// The turn heard first.
    pub turn: Turn,
}

/// Returns the turns to another key heard at the moment, once two bars more, or the end of the piece, have been heard. The key
/// left must be that of a reading offered just before.
pub fn turns(heard: &Heard, config: &OfferConfig) -> Vec<Turn> {
    let stay = heard.shared_pools().turns_heard(heard).at(heard);
    if stay.is_empty() {
        return vec![];
    }
    let mut turns: Vec<Turn> = Vec::new();
    for (place, given) in given_at(heard, config).iter().enumerate() {
        for (before, giver) in turning_histories(heard, given) {
            let (from, to) = (heard.segment(before).function.key, given.label().key);
            let known = turns.iter_mut().find(|turn| (turn.from, turn.to) == (from, to));
            if let Some(turn) = known {
                turn.hearers.extend((turn.hearers.last() != Some(&place)).then_some(place));
            } else if let Some(together) = stay.iter().find(|t| (t.from, t.to) == (from, to)) {
                let (at, together) = (heard.now(), together.slices.clone());
                let (hearers, through) = (vec![place], (before, giver));
                turns.push(Turn { from, to, at, together, hearers, through });
            }
        }
    }
    let Some(before) = heard.now().checked_sub(1).filter(|_| !turns.is_empty()) else { return vec![] };
    let before =
        if heard.is_over() { heard.moved_to(before) } else { heard.when(before, config.settled_lag) };
    let given = given_at(&before, config);
    turns.retain(|turn| given.iter().any(|given| given.label().key == turn.from));
    turns
}

/// The histories of a reading that come to its key at the moment, each as its last hypothesis before and the one it goes on to.
fn turning_histories(heard: &Heard, given: &Given) -> Vec<(KeyHypothesisId, KeyHypothesisId)> {
    let key = given.label().key;
    let in_key = |hypothesis: KeyHypothesisId| heard.segment(hypothesis).function.key == key;
    let ways = given.givers().into_iter().filter(|&giver| in_key(giver)).flat_map(|giver| {
        histories_before(heard, giver)
            .filter(|&before| before != KeyHypothesisId::NONE && !in_key(before))
            .map(move |before| (before, giver))
    });
    ways.collect()
}

fn given_at(heard: &Heard, config: &OfferConfig) -> Vec<Given> {
    OfferPool::for_offers(heard, config).map_or(vec![], |pool| offered_given(heard, &pool, config))
}

/// Joins the turns heard at each moment, in order, into key changes: two turns between the same keys are one change where
/// histories that heard them came to the same state, or where each did with one that a third heard.
pub fn joined(turns: Vec<Turn>) -> Vec<OfferedKeyChange> {
    let places: FastHashMap<(Key, Key, usize), usize> =
        turns.iter().enumerate().map(|(index, turn)| ((turn.from, turn.to, turn.at), index)).collect();
    let mut change_of: Vec<usize> = (0..turns.len()).collect();
    for (index, turn) in turns.iter().enumerate() {
        for other in turn.together.iter().filter_map(|&at| places.get(&(turn.from, turn.to, at))) {
            let (a, b) = (change_of[index], change_of[*other]);
            if a == b {
                continue;
            }
            let (kept, joined) = (a.min(b), a.max(b));
            change_of.iter_mut().filter(|change| **change == joined).for_each(|change| *change = kept);
        }
    }
    let mut last = change_of.clone();
    change_of.iter().enumerate().for_each(|(index, &first)| last[first] = last[first].max(index));
    let firsts = (0..turns.len()).filter(|&index| change_of[index] == index);
    let change = |first: usize| OfferedKeyChange {
        first: turns[first].at,
        last: turns[last[first]].at,
        turn: turns[first].clone(),
    };
    firsts.map(change).collect()
}

/// Returns the key changes that the readings offered at the moments, given in order, hear.
pub fn offered_key_changes<'a>(
    moments: impl Iterator<Item = Heard<'a>>,
    config: &OfferConfig,
) -> Vec<OfferedKeyChange> {
    joined(moments.flat_map(|heard| turns(&heard, config)).collect())
}
