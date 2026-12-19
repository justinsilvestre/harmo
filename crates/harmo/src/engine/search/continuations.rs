//! Extends the hypotheses held, and the chord hypotheses they read, by one more slice.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::hypothesis::Hypothesis;
use crate::engine::key::contexts::KeySliceContext;
use crate::engine::model::{ChordHypothesisId, ChordSegment, HeldBass, KeyHypothesisId, Reading};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::pending::{Pending, Proposed};
use crate::engine::search::segment_extension::extend_segment;
use crate::theory::chord::Chord;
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
    let mut extension = Extension {
        moment,
        rules,
        pending: Proposed::with_capacity(0),
        extended: HashMap::new(),
        chord_fits: HashMap::new(),
    };
    let reads = held.iter().map(|&hypothesis| extension.extend(hypothesis)).collect();
    ChordExtensions { pending: extension.pending, reads }
}

/// Extends every held hypothesis by the moment's slice, each reading the extensions of its
/// chord hypothesis that `ChordExtensions` gives.
pub fn continuations(
    moment: &Moment,
    held: &[KeyHypothesisId],
    chords: ChordExtensions,
    rules: &RuleSet,
) -> Pending {
    let mut pending = Pending {
        chord: chords.pending,
        key: Proposed::with_capacity(held.len()),
        merged: Default::default(),
    };
    let mut key_fits: HashMap<Reading, f32> = HashMap::new();
    for (&parent, all_reads) in held.iter().zip(chords.reads) {
        let hypothesis = *moment.layers.key.get(parent);
        let chord = moment.layers.chord.get(hypothesis.reads).unit.chord;
        let reading = Reading { chord, function: hypothesis.unit };
        let key_fit = *key_fits.entry(reading).or_insert_with(|| {
            rules.key.score_slice(&KeySliceContext::at(moment.heard(), moment.index, &reading, false))
        });
        let (previous, unit, score) = (hypothesis.previous, hypothesis.unit, hypothesis.score + key_fit);
        let admitted = hypothesis.admitted;
        for reads in pending.chord.ids_of(all_reads) {
            pending.key.add(Hypothesis { parent, previous, reads, unit, score, admitted });
        }
    }
    pending
}

/// The chord hypotheses extended so far, with the chord slice rules' scores already computed.
struct Extension<'a> {
    moment: &'a Moment<'a>,
    rules: &'a RuleSet,
    pending: Proposed<ChordSegment, u32>,
    /// The extension of each chord hypothesis extended so far.
    extended: HashMap<ChordHypothesisId, Range<u32>>,
    chord_fits: HashMap<(Chord, Option<HeldBass>, u8), f32>,
}

impl Extension<'_> {
    /// Returns the extension of the chord hypothesis that a hypothesis reads.
    fn extend(&mut self, hypothesis: KeyHypothesisId) -> Range<u32> {
        let reads = self.moment.layers.key.get(hypothesis).reads;
        let segment = self.moment.layers.chord.get(reads).unit;
        let chord_fit = self.chord_fit(segment.chord, segment.held_bass, segment.members_heard);
        self.extend_chord_hypothesis(reads, chord_fit)
    }

    /// Returns the extension of a chord hypothesis by the slice, given its chord's fit to the slice.
    fn extend_chord_hypothesis(&mut self, id: ChordHypothesisId, chord_fit: f32) -> Range<u32> {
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
            score: chord_hypothesis.score + chord_fit,
            admitted: None,
        };
        let extended = self.pending.add_with_rivals(next, &chord_hypothesis.unit.bass);
        self.extended.insert(id, extended.clone());
        extended
    }

    fn chord_fit(&mut self, chord: Chord, held_bass: Option<HeldBass>, members_heard: u8) -> f32 {
        let (moment, rules) = (self.moment, self.rules);
        *self.chord_fits.entry((chord, held_bass, members_heard)).or_insert_with(|| {
            let context = ChordSliceContext::at(moment.slices, moment.index, chord, false)
                .over(held_bass)
                .after_hearing(members_heard);
            rules.chord.score_slice(&context)
        })
    }
}
