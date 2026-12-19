//! Extends the hypotheses held, and the chord hypotheses they read, by one more slice.

use crate::engine::hypothesis::Hypothesis;
use crate::engine::model::{ChordHypothesisId, ChordSegment, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::pending::{Pending, Proposed};
use crate::engine::search::segment_extension::extend_segment;
use std::collections::HashMap;
use std::ops::Range;

/// The chord hypotheses of the held hypotheses extended by a slice,
/// with the extensions that each held hypothesis reads, in order.
pub struct ChordExtensions {
    pub pending: Proposed<ChordSegment, u32>,
    pub reads: Vec<Range<u32>>,
}

/// Extends the chord hypothesis that each held hypothesis reads by the moment's slice.
/// Each chord hypothesis is extended once, however many hypotheses read it.
pub fn extend_chord_hypotheses(
    moment: &Moment,
    held: &[KeyHypothesisId],
    rules: &RuleSet,
) -> ChordExtensions {
    let mut extension =
        Extension { moment, rules, pending: Proposed::with_capacity(0), extended: HashMap::new() };
    let reads = held.iter().map(|&hypothesis| extension.extend(hypothesis)).collect();
    ChordExtensions { pending: extension.pending, reads }
}

/// Extends every held hypothesis by the moment's slice, each reading the extensions of its
/// chord hypothesis that `ChordExtensions` gives.
pub fn continuations(moment: &Moment, held: &[KeyHypothesisId], chords: ChordExtensions) -> Pending {
    let mut pending = Pending {
        chord: chords.pending,
        key: Proposed::with_capacity(held.len()),
        merged: Default::default(),
    };
    for (&parent, all_reads) in held.iter().zip(chords.reads) {
        let hypothesis = *moment.layers.key.get(parent);
        let (previous, unit, score) = (hypothesis.previous, hypothesis.unit, hypothesis.score);
        let admitted = hypothesis.admitted;
        for reads in pending.chord.ids_of(all_reads) {
            pending.key.add(Hypothesis { parent, previous, reads, unit, score, admitted });
        }
    }
    pending
}

/// The chord hypotheses extended so far.
struct Extension<'a> {
    moment: &'a Moment<'a>,
    rules: &'a RuleSet,
    pending: Proposed<ChordSegment, u32>,
    /// The extension of each chord hypothesis extended so far.
    extended: HashMap<ChordHypothesisId, Range<u32>>,
}

impl Extension<'_> {
    /// Returns the extension of the chord hypothesis that a hypothesis reads.
    fn extend(&mut self, hypothesis: KeyHypothesisId) -> Range<u32> {
        let reads = self.moment.layers.key.get(hypothesis).reads;
        self.extend_chord_hypothesis(reads)
    }

    /// Returns the extension of a chord hypothesis by the slice.
    fn extend_chord_hypothesis(&mut self, id: ChordHypothesisId) -> Range<u32> {
        if let Some(extended) = self.extended.get(&id) {
            return extended.clone();
        }
        let chord_hypothesis = self.moment.layers.chord.get(id);
        let next = Hypothesis {
            parent: id,
            previous: chord_hypothesis.previous,
            reads: self.moment.index as u32,
            unit: extend_segment(
                chord_hypothesis.unit,
                self.moment.slice(),
                &self.moment.bass_memory(),
                self.rules,
            ),
            score: chord_hypothesis.score,
            admitted: None,
        };
        let extended = self.pending.add_with_rivals(next, &chord_hypothesis.unit.bass);
        self.extended.insert(id, extended.clone());
        extended
    }
}
