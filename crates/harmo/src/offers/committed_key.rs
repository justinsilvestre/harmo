//! The committed key at the time: the key a listener holds at each moment, changed only when no state held holds it
//! any longer.
//!
//! At each slice, the states held a short time later (see `OfferConfig::offer_lag`) read the slice in several keys.
//! The keys are put in an order: the order in which the states holding them were stored, or by how many states hold
//! each (Temperley 2007, pp. 116–118, reads a key's probability as a sum over the analyses that hold it). The
//! committed key starts as the leading key at the first slice whose states hold a key, and changes to the leading key
//! only when no state held holds the committed key any longer. A listener holds a key once heard for many seconds
//! (Farbood 2016), so this is the key a listener would name, beside the key of the first state held.

use crate::engine::model::KeyHypothesisId;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::score::slicing::Slice;
use crate::theory::key::Key;

/// How the keys that the states held read a slice in are put in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyOrder {
    /// In the order of the first state holding each key.
    FirstHeld,
    /// By how many states hold each key, most first; keys held by as many states keep the order of `FirstHeld`.
    MostHeld,
}

impl KeyOrder {
    pub fn name(self) -> &'static str {
        match self {
            KeyOrder::FirstHeld => "first held",
            KeyOrder::MostHeld => "most held",
        }
    }
}

/// The orders that the bench reports.
pub const KEY_ORDERS: [KeyOrder; 2] = [KeyOrder::FirstHeld, KeyOrder::MostHeld];

/// A key held by some states for one slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldKey {
    pub key: Key,
    /// The first state holding the key.
    pub holder: KeyHypothesisId,
    /// How many states hold the key.
    pub holders: usize,
}

/// Returns, for each slice, the committed key at the time with its first holder,
/// or `None` where no state held holds a key. The listener walks the slices in order, each heard `lag`
/// quarter notes after it begins, and carries the committed key forward.
pub fn committed_keys(
    analysis: &Analysis,
    slices: &[Slice],
    lag: f64,
    order: KeyOrder,
) -> Vec<Option<HeldKey>> {
    let mut commitment = Commitment::default();
    Heard::moments(analysis, slices, lag).map(|heard| commitment.hear(&held_keys(&heard, order))).collect()
}

/// Walks the slices in order, keeping the committed key while some state held holds it.
/// Each slice's keys must be given in order.
pub fn commit(held: &[Vec<HeldKey>]) -> Vec<Option<HeldKey>> {
    let mut commitment = Commitment::default();
    held.iter().map(|slice| commitment.hear(slice)).collect()
}

/// The key the listener is committed to so far.
#[derive(Default)]
pub struct Commitment {
    committed: Option<Key>,
}

impl Commitment {
    /// Hears the keys held at the next slice, in order, and returns the key committed to there,
    /// which is kept while some state holds it.
    pub fn hear(&mut self, held: &[HeldKey]) -> Option<HeldKey> {
        let leader = held.first()?;
        let kept = self.committed.and_then(|key| held.iter().find(|held| held.key == key));
        let next = *kept.unwrap_or(leader);
        self.committed = Some(next.key);
        Some(next)
    }
}

/// Returns the keys in which the states held after the last slice heard read the slice heard now, in order.
pub fn held_keys(heard: &Heard, order: KeyOrder) -> Vec<HeldKey> {
    let Some(beam) = heard.latest_beam() else {
        return vec![];
    };
    let keyed = beam.iter().filter_map(|hypothesis| {
        let key = heard.segment_at(hypothesis, heard.now())?.function.key;
        Some((key, hypothesis))
    });
    ordered(keyed, order)
}

/// Groups states, given in the order they were stored, by key and returns the keys in order.
pub fn ordered(keyed: impl Iterator<Item = (Key, KeyHypothesisId)>, order: KeyOrder) -> Vec<HeldKey> {
    let mut held: Vec<HeldKey> = Vec::new();
    for (key, holder) in keyed {
        match held.iter_mut().find(|held| held.key == key) {
            Some(held) => held.holders += 1,
            None => held.push(HeldKey { key, holder, holders: 1 }),
        }
    }
    if order == KeyOrder::MostHeld {
        held.sort_by_key(|held| std::cmp::Reverse(held.holders));
    }
    held
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> Key {
        Key::parse(name, "major").unwrap()
    }

    fn held(name: &str) -> HeldKey {
        HeldKey { key: key(name), holder: KeyHypothesisId::new(0), holders: 1 }
    }

    fn committed(slices: &[Vec<HeldKey>]) -> Vec<Option<Key>> {
        commit(slices).into_iter().map(|h| h.map(|h| h.key)).collect()
    }

    #[test]
    fn the_opening_commits_to_the_leading_key() {
        assert_eq!(committed(&[vec![held("G"), held("C")]]), vec![Some(key("G"))]);
    }

    #[test]
    fn a_committed_key_still_held_is_kept() {
        let slices = [vec![held("C")], vec![held("G"), held("C")]];
        assert_eq!(committed(&slices)[1], Some(key("C")));
    }

    #[test]
    fn a_committed_key_that_no_hypothesis_holds_gives_way_to_the_leader() {
        let slices = [vec![held("C")], vec![held("G"), held("D")]];
        assert_eq!(committed(&slices)[1], Some(key("G")));
    }

    #[test]
    fn a_slice_without_keys_has_none_and_keeps_the_commitment() {
        let slices = [vec![held("C")], vec![], vec![held("G"), held("C")]];
        assert_eq!(committed(&slices), vec![Some(key("C")), None, Some(key("C"))]);
    }

    fn keyed(names: &[&str]) -> Vec<(Key, KeyHypothesisId)> {
        names.iter().enumerate().map(|(i, k)| (key(k), KeyHypothesisId::new(i as u32))).collect()
    }

    #[test]
    fn the_first_held_order_is_the_order_of_the_first_holders() {
        let held = ordered(keyed(&["C", "G", "G"]).into_iter(), KeyOrder::FirstHeld);
        assert_eq!(held.iter().map(|h| h.key).collect::<Vec<_>>(), vec![key("C"), key("G")]);
    }

    #[test]
    fn the_most_held_order_puts_a_key_with_more_holders_ahead() {
        let held = ordered(keyed(&["C", "G", "G"]).into_iter(), KeyOrder::MostHeld);
        assert_eq!(held[0].key, key("G"));
    }

    #[test]
    fn a_key_keeps_its_first_holder() {
        let held = ordered(keyed(&["C", "G", "G"]).into_iter(), KeyOrder::MostHeld);
        assert_eq!(held[0].holder, KeyHypothesisId::new(1));
    }
}
