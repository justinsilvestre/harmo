//! How often the committed key at the time is the expert's, and how often it changes,
//! beside the same counts for the key at the time of the best hypothesis (see `committed_key`).
//!
//! Only frames that the main expert labels count, as in `stability`.

use super::equivalence::detail::JudgedReading;
use super::equivalence::{ExpertView, Judging};
use super::practical::key::Judged;
use super::practical::key::key_category;
use super::practical::{Category, Refinements};
use super::runner::{BenchPiece, EvalConfig, slice_values_by_frame};
use super::stability::kinds::{is_change, undone_changes};
use harmo::engine::search::Analysis;
use harmo::offers::committed_key::{KEY_BELIEFS, committed_keys};
use harmo::offers::offered::holders::reading_at;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};

/// The counts of one source of keys at the time over the frames the main expert labels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KeyAtTime {
    /// The frames with a key at the time.
    pub frames: u64,
    /// Those whose key is the expert's.
    pub right: u64,
    /// Those whose key alone is right, written differently or defensible (see `practical::key::key_category`).
    /// Older runs lack them.
    #[serde(default)]
    pub acceptable: u64,
    pub changes: u64,
    /// The changes undone within `UNDONE_WITHIN` (see `stability::kinds`).
    pub undone: u64,
}

impl KeyAtTime {
    pub fn merge(&mut self, other: &KeyAtTime) {
        self.frames += other.frames;
        self.right += other.right;
        self.acceptable += other.acceptable;
        self.changes += other.changes;
        self.undone += other.undone;
    }

    /// The counts in the order the intervals read them.
    pub fn values(&self) -> [f64; 5] {
        [self.frames, self.right, self.acceptable, self.changes, self.undone].map(|c| c as f64)
    }
}

/// The key at the time of the best hypothesis and the committed key under each of `KEY_BELIEFS`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CommittedKeyCounts {
    pub bars: u64,
    pub present: KeyAtTime,
    pub committed: [KeyAtTime; KEY_BELIEFS.len()],
}

impl CommittedKeyCounts {
    pub fn merge(&mut self, other: &CommittedKeyCounts) {
        self.bars += other.bars;
        self.present.merge(&other.present);
        self.committed.iter_mut().zip(&other.committed).for_each(|(mine, theirs)| mine.merge(theirs));
    }
}

/// Counts one piece; `now` holds the readings at the time of the best hypothesis.
pub fn committed_key_counts(
    analysis: &Analysis,
    piece: &BenchPiece,
    now: &[Option<Label>],
    config: &EvalConfig,
) -> CommittedKeyCounts {
    let main = piece.expert_view(0, Judging { inversion_heard: true, ..config.judging() });
    let committed = KEY_BELIEFS.map(|belief| {
        let labels = committed_frames(analysis, piece, now.len(), (config, belief));
        key_at_time(&main, &labels)
    });
    CommittedKeyCounts { bars: piece.measures.len() as u64, present: key_at_time(&main, now), committed }
}

/// Returns, for each frame, the reading of the committed key's best holder.
fn committed_frames(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    (config, belief): (&EvalConfig, harmo::offers::committed_key::KeyBelief),
) -> Vec<Option<Label>> {
    let slices = &piece.slices;
    let held = committed_keys(
        analysis,
        slices,
        (config.offers.offer_lag, config.offers.interpretive_margin),
        belief,
    );
    let per_slice: Vec<Option<Label>> =
        held.iter().enumerate().map(|(at, h)| h.and_then(|h| reading_at(analysis, h.holder, at))).collect();
    slice_values_by_frame(slices, count, &per_slice)
}

/// Counts the keys of `labels` against the expert of `main`.
fn key_at_time(main: &ExpertView, labels: &[Option<Label>]) -> KeyAtTime {
    let reading = JudgedReading::new(labels);
    let mut counts = KeyAtTime::default();
    for (frame, truth) in main.labels.iter().enumerate() {
        let (Some(truth), Some(label)) = (truth, labels[frame]) else { continue };
        counts.frames += 1;
        counts.right += (label.key == truth.key) as u64;
        let category =
            key_category(main, &reading, frame, (Refinements::ADOPTED.related_keys, Judged::Alone));
        counts.acceptable += category.is_some_and(Category::is_acceptable) as u64;
    }
    let keys: Vec<Option<Key>> =
        main.labels.iter().zip(labels).map(|(e, l)| e.and(*l).map(|l| l.key)).collect();
    let changes: Vec<usize> = (1..keys.len()).filter(|&f| is_change(&keys, f)).collect();
    KeyAtTime { changes: changes.len() as u64, undone: undone_changes(&keys, &changes), ..counts }
}
