//! Judges the key changes offered against the experts': how many of the main expert's changes are offered where the
//! expert begins the new key, how many would be by chance, and how many of the changes offered an expert accounts for.

pub mod report;

use harmo::offers::offered::key_changes::OfferedKeyChange;
use harmo::score::frames::FRAME;
use harmo::score::slicing::Slice;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};

/// How far outside the range in which a change is offered an expert may begin the new key, in quarter notes.
const TOLERANCE: f64 = 1.0;

/// An expert's change of key: where the expert's first chord in the new key begins, and the two keys.
type Change = (f64, Key, Key);

/// The key changes offered of a piece against the experts'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KeyChangeCounts {
    /// The main expert's changes of key.
    pub labels: u64,
    /// Those offered between the same keys, the new one beginning where the expert begins it.
    pub labels_offered: u64,
    /// How many would be offered so if each fell anywhere in the piece with equal chance: a change offered over a long
    /// range is met more often by chance.
    pub by_chance: f64,
    /// The changes offered.
    pub offered: u64,
    /// Those that match a change of some expert.
    pub matched: u64,
    /// Those of the others within whose range some expert tonicizes the new key within the old one.
    pub tonicized: u64,
    /// The length of the ranges in which they may begin, in quarter notes, summed.
    pub range: f64,
}

/// Judges the changes offered of a piece against its analyses, the main expert's first.
pub fn count_key_changes(
    offered: &[OfferedKeyChange],
    slices: &[Slice],
    analyses: &[&[Option<Label>]],
) -> KeyChangeCounts {
    let end = slices.last().map_or(0.0, |slice| slice.start + slice.duration);
    let span = |change: &OfferedKeyChange| {
        (slices[change.first].start - TOLERANCE, slices[change.last].start + TOLERANCE + 1e-6)
    };
    let is_match = |change: &OfferedKeyChange, &(time, from, to): &Change| {
        let (first, last) = span(change);
        (change.turn.from, change.turn.to) == (from, to) && (first..=last).contains(&time)
    };
    let labels = analyses.first().map_or(vec![], |labels| changes_of(labels));
    let every: Vec<Change> = analyses.iter().flat_map(|labels| changes_of(labels)).collect();
    let covered = |&(_, from, to): &Change| {
        let alike = offered.iter().filter(|change| (change.turn.from, change.turn.to) == (from, to));
        covered(alike.map(span).map(|(first, last)| (first.max(0.0), last.min(end))).collect()) / end
    };
    let is_matched = |change: &&OfferedKeyChange| every.iter().any(|label| is_match(change, label));
    let is_tonicized = |change: &&OfferedKeyChange| {
        let (first, last) = span(change);
        let frames = frame(first)..=frame(last);
        let turns = |label: &Label| label.key == change.turn.from && label.tonicized == Some(change.turn.to);
        analyses.iter().any(|labels| {
            frames.clone().any(|f| labels.get(f).is_some_and(|l| l.as_ref().is_some_and(turns)))
        })
    };
    KeyChangeCounts {
        labels: labels.len() as u64,
        labels_offered: labels
            .iter()
            .filter(|label| offered.iter().any(|change| is_match(change, label)))
            .count() as u64,
        by_chance: labels.iter().map(covered).sum(),
        offered: offered.len() as u64,
        matched: offered.iter().filter(is_matched).count() as u64,
        tonicized: offered.iter().filter(|change| !is_matched(change) && is_tonicized(change)).count() as u64,
        range: offered.iter().map(|change| slices[change.last].start - slices[change.first].start).sum(),
    }
}

fn frame(time: f64) -> usize {
    (time.max(0.0) / FRAME).round() as usize
}

/// The changes of key of an analysis given as its frames.
fn changes_of(labels: &[Option<Label>]) -> Vec<Change> {
    let keys: Vec<(usize, Key)> =
        labels.iter().enumerate().filter_map(|(at, label)| Some((at, label.as_ref()?.key))).collect();
    let changes = keys.windows(2).filter(|pair| pair[0].1 != pair[1].1);
    changes.map(|pair| (pair[1].0 as f64 * FRAME, pair[0].1, pair[1].1)).collect()
}

/// The time that the spans cover together.
fn covered(mut spans: Vec<(f64, f64)>) -> f64 {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut total, mut until) = (0.0, f64::NEG_INFINITY);
    for (first, last) in spans {
        total += (last - first.max(until)).max(0.0);
        until = until.max(last);
    }
    total
}
