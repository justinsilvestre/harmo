//! The committed key of the analysis document: the key a listener names at each moment, which changes only when no
//! state held holds it any longer, beside the key that leads at the time.
//!
//! It is a report read from the beams and changes nothing in the search or in any reading.

use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::committed_key::{HeldKey, KeyOrder, commit, held_keys};
use crate::offers::config::OfferConfig;
use crate::score::model::Score;
use crate::score::slicing::Slice;
use serde::Serialize;

/// A stretch of slices over which the committed key and the leading key stay the same.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct CommittedKeyOutput {
    /// The first slice of the stretch. The stretch lasts until the next one begins.
    pub slice: usize,
    pub time: f64,
    pub measure: String,
    /// The key the listener is committed to.
    pub key: String,
    /// The key of the first hypothesis held, which is another key while a later one still holds the committed key.
    pub leading_key: String,
    /// The slice whose beam the first slice of the stretch is read from.
    pub beam_slice: usize,
    /// The last slice that must have been heard before the listener knows of the stretch.
    pub given_slice: usize,
}

/// What reading the committed key needs.
pub struct CommittedKeyContext<'a> {
    pub score: &'a Score,
    pub slices: &'a [Slice],
    pub analysis: &'a Analysis,
    pub config: &'a OfferConfig,
}

/// The first slice of a stretch with its committed key and its leading key.
type Stretch = (usize, String, String);

/// Describes the committed key and the leading key over the piece, as stretches in which neither changes.
/// A slice whose beam holds no key continues the stretch before it.
pub fn committed_keys_output(context: &CommittedKeyContext) -> Vec<CommittedKeyOutput> {
    let (slices, config) = (context.slices, context.config);
    let moments = Heard::moments(context.analysis, slices, config.offer_lag);
    let held: Vec<Vec<HeldKey>> = moments.map(|heard| held_keys(&heard, KeyOrder::FirstHeld)).collect();
    let committed = commit(&held);
    let pairs = committed.iter().zip(&held).enumerate().filter_map(|(at, (committed, held))| {
        Some((at, committed.as_ref()?.key.name(), held.first()?.key.name()))
    });
    stretches(pairs).into_iter().map(|stretch| stretch_output(context, stretch)).collect()
}

/// Keeps, of each run of slices with the same pair of keys, the first.
fn stretches(pairs: impl Iterator<Item = Stretch>) -> Vec<Stretch> {
    let mut kept: Vec<Stretch> = Vec::new();
    for (at, key, leading) in pairs {
        let continues = kept.last().is_some_and(|(_, k, l)| *k == key && *l == leading);
        if !continues {
            kept.push((at, key, leading));
        }
    }
    kept
}

fn stretch_output(context: &CommittedKeyContext, (at, key, leading_key): Stretch) -> CommittedKeyOutput {
    let slice = &context.slices[at];
    let heard = Heard::at(context.analysis, context.slices, at, context.config.offer_lag);
    CommittedKeyOutput {
        slice: at,
        time: slice.start,
        measure: context.score.measures[slice.measure].number.clone(),
        key,
        leading_key,
        beam_slice: heard.last(),
        given_slice: heard.given_through(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(at: usize, key: &str, leading: &str) -> Stretch {
        (at, key.to_string(), leading.to_string())
    }

    #[test]
    fn slices_with_the_same_keys_make_one_stretch() {
        let pairs = [pair(0, "C", "C"), pair(1, "C", "C"), pair(2, "C", "G")];
        assert_eq!(stretches(pairs.into_iter()), vec![pair(0, "C", "C"), pair(2, "C", "G")]);
    }

    #[test]
    fn a_stretch_begins_where_the_leading_key_changes_back() {
        let pairs = [pair(0, "C", "G"), pair(3, "C", "C")];
        assert_eq!(stretches(pairs.into_iter()).len(), 2);
    }
}
