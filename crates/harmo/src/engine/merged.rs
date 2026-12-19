//! The pasts merged in the search: for each stored hypothesis, the other histories that left the same listener state
//! (see `search::listener`), or that led into the segment it opens, kept beside it so that the readings offered
//! count each one as held (docs/design/listener-state.md, principle 5).

pub mod pasts;

use super::layers::Store;
use super::model::{ChordHypothesisId, ChordSegment, Function, KeyHypothesisId};
use crate::theory::chord::Chord;
use pasts::PastsRecord;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// A hearing of the music before a new segment that was merged into the hypothesis that opened it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Merged {
    /// The hypothesis left, whose last slice is the one before the new segment.
    pub hypothesis: KeyHypothesisId,
    /// How much less well it led into the new segment than the hypothesis it opened after: nothing in the search
    /// that holds a listener state, which computes no score.
    pub deficit: f32,
}

impl Merged {
    /// Returns a hypothesis merged in the search that holds a listener state, where no score tells it from the one
    /// it was merged into.
    pub fn unscored(hypothesis: KeyHypothesisId) -> Merged {
        Merged { hypothesis, deficit: 0.0 }
    }
}

/// The hearings merged at each new segment kept by the search.
#[derive(Clone, Debug, Default)]
pub struct MergedHearings {
    /// Every past merged into each stored hypothesis.
    pub pasts: PastsRecord,
    /// The pasts merged where a segment opens into the hypotheses stored at the slice under way, until the slice's
    /// pasts are written.
    opening_pasts: Vec<(u32, Vec<Merged>)>,
}

impl MergedHearings {
    pub const fn new() -> MergedHearings {
        MergedHearings { pasts: PastsRecord::new(), opening_pasts: Vec::new() }
    }

    /// Returns the hearings recorded for the first `count` key hypotheses stored, and for no later one.
    pub fn of_first(&self, count: usize) -> MergedHearings {
        MergedHearings { pasts: self.pasts.of_first(count as u32), opening_pasts: Vec::new() }
    }

    /// Returns the pasts kept beside a stored hypothesis in the search that holds a listener state: the stored
    /// hypotheses of the slice before, other than its parent, whose histories were merged into it.
    pub fn pasts_of(&self, hypothesis: KeyHypothesisId) -> pasts::Pasts<'_> {
        self.pasts.of(hypothesis)
    }

    /// Returns how many stored hypotheses have pasts recorded, how many pasts are recorded in all, and about how
    /// many bytes the record takes up.
    pub fn size(&self) -> (usize, usize, usize) {
        self.pasts.size()
    }
}

/// What identifies a new segment before it is stored: the hypothesis it opens after, and its reading.
pub type MergeKey = (u32, u64);

/// Returns the key of a new segment opened after `parent` with the given reading.
pub fn merge_key(parent: KeyHypothesisId, function: &Function, chord: &Chord) -> MergeKey {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    function.hash(&mut hasher);
    chord.hash(&mut hasher);
    (parent.0, hasher.finish())
}

/// The hearings merged at the new segments proposed on one slice, by key.
pub type PendingMerged = HashMap<MergeKey, Vec<Merged>>;

impl MergedHearings {
    /// Records the hearings merged into the hypotheses just stored that open a segment, from those proposed at
    /// their slice, to be written with the slice's pasts (`record_pasts`).
    pub fn record(
        &mut self,
        (key, chord): (&Store<Function, ChordHypothesisId>, &Store<ChordSegment, u32>),
        pending: &PendingMerged,
        stored: &[KeyHypothesisId],
    ) {
        for &id in stored {
            let hypothesis = key.get(id);
            if hypothesis.parent != hypothesis.previous || hypothesis.parent == KeyHypothesisId::NONE {
                continue;
            }
            let segment_chord = &chord.get(hypothesis.reads).unit.chord;
            let merge = merge_key(hypothesis.parent, &hypothesis.unit, segment_chord);
            if let Some(merged) = pending.get(&merge) {
                self.opening_pasts.push((id.0, merged.clone()));
            }
        }
    }

    /// Records the pasts merged into each hypothesis just stored because they left the same listener state
    /// (see `search::listener`), with any merged where its segment opened. Unlike those, they are recorded for
    /// hypotheses that extend a segment as well. Every past is recorded, whatever its standing, and once. How far
    /// below the hypothesis it was merged into a past stands is not recorded: it is read from the scores of the two
    /// histories at the slice before (`OfferPool`).
    pub fn record_pasts(&mut self, stored: &[KeyHypothesisId], pasts: Vec<Vec<Merged>>) {
        let mut entries = std::mem::take(&mut self.opening_pasts);
        entries.extend(stored.iter().zip(pasts).filter(|(_, p)| !p.is_empty()).map(|(id, p)| (id.0, p)));
        entries.sort_by_key(|(id, _)| *id);
        let mut joined: Vec<(u32, Vec<Merged>)> = Vec::with_capacity(entries.len());
        for (id, pasts) in entries {
            match joined.last_mut().filter(|(last, _)| *last == id) {
                Some((_, kept)) => kept.extend(pasts),
                None => joined.push((id, pasts)),
            }
        }
        let joined: Vec<(u32, Vec<KeyHypothesisId>)> =
            joined.into_iter().map(|(id, pasts)| (id, each_once(pasts))).collect();
        self.pasts.write_slice(&joined);
    }
}

/// Returns the histories of the hearings given, each once.
fn each_once(hearings: Vec<Merged>) -> Vec<KeyHypothesisId> {
    let mut histories: Vec<KeyHypothesisId> =
        hearings.into_iter().map(|hearing| hearing.hypothesis).collect();
    histories.sort_unstable_by_key(|history| history.0);
    histories.dedup();
    histories
}
