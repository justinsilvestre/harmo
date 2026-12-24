//! The key changes that the readings offered at each moment hear begin there.

use crate::engine::path::SegmentReading;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_holders;
use crate::readers::modulation::{KeyChange, key_changes};
use crate::readers::tonicization::{Notation, Tonicization, tonicizations};
use crate::theory::key::Key;
use crate::theory::label::Label;

/// A key change offered, and the slices between which the new key may begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OfferedKeyChange {
    pub from: Key,
    pub to: Key,
    pub first: usize,
    pub last: usize,
}

/// Returns the key changes that the readings offered at the moments hear begin at them, each once at a moment.
pub fn offered_key_changes<'a>(
    moments: impl Iterator<Item = Heard<'a>>,
    config: &OfferConfig,
) -> Vec<OfferedKeyChange> {
    let mut offered = Vec::new();
    for heard in moments {
        let Some(pool) = OfferPool::for_offers(&heard, config) else { continue };
        let first = offered.len();
        for (hypothesis, _) in offered_holders(&heard, &pool, config) {
            for change in key_changes_now(&heard, &heard.segments_of(hypothesis)) {
                let (from, to, now) = (change.from, change.to, heard.now());
                let change = OfferedKeyChange { from, to, first: now, last: now };
                if !offered[first..].contains(&change) {
                    offered.push(change);
                }
            }
        }
    }
    offered
}

/// Returns the key changes of a reading, given as its segments, whose first chord in the new key begins at the moment.
pub fn key_changes_now(heard: &Heard, segments: &[SegmentReading]) -> Vec<KeyChange> {
    let chords: Vec<Label> = segments.iter().map(|segment| segment.label).collect();
    let turns = tonicizations(&chords);
    let begins_now = |change: &KeyChange| segments[change.at].slices.0 == heard.now();
    let is_heard = |change: &KeyChange| begins_now(change) && !is_way_through_area(change, &turns);
    key_changes(&chords).into_iter().filter(is_heard).collect()
}

/// Reports whether a key change is the way into or out of a brief key area that the same reading hears as a
/// tonicization, where the key around the area stays.
fn is_way_through_area(change: &KeyChange, turns: &[Tonicization]) -> bool {
    turns.iter().any(|turn| {
        let keys = [turn.home, turn.key];
        let is_between = keys.contains(&change.from) && keys.contains(&change.to);
        let is_at_edge = change.at == turn.first || change.at == turn.last + 1;
        turn.notation == Notation::BriefKeyArea && is_between && is_at_edge
    })
}
