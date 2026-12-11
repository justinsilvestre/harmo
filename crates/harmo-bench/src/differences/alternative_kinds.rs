//! The alternatives offered beside the first reading, counted by how each differs from it, and the moments where
//! an unexplained reading is listed ahead of an acceptable one, by how the two differ.

use super::settled_offers::OfferedFrame;
use crate::practical::ACCEPTABLE;
use crate::practical::counts::CategoryCounts;
use crate::practical::tally::OfferedVerdict;
use harmo::offers::label_relation::label_relation;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The counts for one kind of difference.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KindCounts {
    /// Alternatives of this kind, by the verdict on the whole reading.
    pub whole: CategoryCounts,
    /// Alternatives of this kind whose key alone is unexplained.
    pub key_unexplained: u64,
    /// Alternatives of this kind whose chord alone is unexplained.
    pub chord_unexplained: u64,
    /// Moments where the first unexplained reading listed ahead of an acceptable one differs from the first
    /// acceptable reading after it in this way.
    pub misordered: u64,
}

impl KindCounts {
    pub fn merge(&mut self, other: &KindCounts) {
        self.whole.iter_mut().zip(other.whole).for_each(|(count, extra)| *count += extra);
        self.key_unexplained += other.key_unexplained;
        self.chord_unexplained += other.chord_unexplained;
        self.misordered += other.misordered;
    }

    /// The alternatives that are right, written differently or defensible.
    pub fn acceptable(&self) -> u64 {
        self.whole[..ACCEPTABLE].iter().sum()
    }

    pub fn unexplained(&self) -> u64 {
        self.whole[ACCEPTABLE..].iter().sum()
    }
}

/// The alternatives of a piece or set, by kind of difference, such as "key: relative".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AlternativeTally {
    /// Frames that the main expert labels.
    pub frames: u64,
    pub kinds: BTreeMap<String, KindCounts>,
}

impl AlternativeTally {
    /// Adds a frame's readings offered, best first, with their verdicts.
    pub fn add_frame(&mut self, (offered, verdicts): OfferedFrame) {
        self.frames += 1;
        let first = offered.first();
        for (label, verdict) in offered.iter().zip(verdicts).skip(1) {
            let kind = self.kind(label, first.unwrap_or(label));
            kind.whole[verdict.kind.category() as usize] += 1;
            kind.key_unexplained += !verdict.key.is_acceptable() as u64;
            kind.chord_unexplained += !verdict.chord.is_acceptable() as u64;
        }
        if let Some((unexplained, acceptable)) = misordered_pair(verdicts) {
            self.kind(&offered[unexplained], &offered[acceptable]).misordered += 1;
        }
    }

    pub fn merge(&mut self, other: &AlternativeTally) {
        self.frames += other.frames;
        for (name, counts) in &other.kinds {
            self.kinds.entry(name.clone()).or_default().merge(counts);
        }
    }

    /// Returns the counts of every kind summed.
    pub fn total(&self) -> KindCounts {
        let mut total = KindCounts::default();
        self.kinds.values().for_each(|counts| total.merge(counts));
        total
    }

    fn kind(&mut self, label: &Label, against: &Label) -> &mut KindCounts {
        self.kinds.entry(kind_name(label, against)).or_default()
    }
}

/// Names how a reading differs from another, such as "key: relative" or "chord: another root".
pub fn kind_name(label: &Label, against: &Label) -> String {
    let (differs_in, relation) = label_relation(label, against);
    format!("{differs_in}: {relation}")
}

/// Returns the places of the first unexplained reading and of the first acceptable reading after it,
/// where there is one.
fn misordered_pair(verdicts: &[OfferedVerdict]) -> Option<(usize, usize)> {
    let is_unexplained = |v: &OfferedVerdict| !v.kind.category().is_acceptable();
    let unexplained = verdicts.iter().position(is_unexplained)?;
    let after = verdicts[unexplained..].iter().position(|v| !is_unexplained(v))?;
    Some((unexplained, unexplained + after))
}
