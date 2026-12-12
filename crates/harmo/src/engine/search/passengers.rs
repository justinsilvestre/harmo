//! The members of a group of unsettled readings that the search carries without extending (see `cloud`).
//!
//! Where a group's members differ only in what the notes have not yet told apart, holding each one would have
//! every member open what follows. Instead the group's best member, its **carrier**, is held, together with the
//! best member in each other key; the others are stored where they joined, and carried. No member is dropped:
//! as soon as a note struck is a member of a carried chord and not of the carrier's, or the reverse, or the
//! carrier is no longer held, the carried member is brought up to the slice by scoring it over the slices it
//! was carried through, from the same rules as if it had been held, and held again. It then reads the music it
//! was carried through as its own chord, with its own numeral. This uses only the notes up to the slice.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::hypothesis::Hypothesis;
use crate::engine::key::contexts::KeySliceContext;
use crate::engine::layers::Layers;
use crate::engine::model::{KeyHypothesisId, Reading};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::segment_extension::extend_segment;
use crate::score::slicing::Slice;
use std::collections::HashMap;

/// A stored hypothesis carried by another.
#[derive(Clone, Copy, Debug)]
pub struct Passenger {
    pub hypothesis: KeyHypothesisId,
    pub carrier: KeyHypothesisId,
}

/// Carries passengers from slice to slice: follows each carrier to its extension, and returns the passengers
/// that the notes of the slice or the loss of their carrier set apart, brought up to the slice and stored.
pub fn carry(
    passengers: Vec<Passenger>,
    extensions: &HashMap<KeyHypothesisId, KeyHypothesisId>,
    (layers, slices, index): (&mut Layers, &[Slice], usize),
    rules: &RuleSet,
) -> (Vec<Passenger>, Vec<KeyHypothesisId>) {
    let mut carried = Vec::new();
    let mut released = Vec::new();
    for passenger in passengers {
        let carrier = extensions.get(&passenger.carrier).copied();
        match carrier {
            Some(carrier) if !is_told_apart(layers, &slices[index], passenger.hypothesis, carrier) => {
                carried.push(Passenger { carrier, ..passenger });
            }
            _ => released.push(bring_up(layers, (slices, index), passenger.hypothesis, rules)),
        }
    }
    (carried, released)
}

/// Reports whether a note struck on the slice is a member of one hypothesis's chord and not of the other's.
fn is_told_apart(layers: &Layers, slice: &Slice, a: KeyHypothesisId, b: KeyHypothesisId) -> bool {
    let (a, b) = (layers.chord_hypothesis_of(a).unit.chord, layers.chord_hypothesis_of(b).unit.chord);
    let struck = slice.notes.iter().filter(|note| note.attacked);
    struck.into_iter().any(|note| {
        a.member_index_enharmonic(note.tpc).is_some() != b.member_index_enharmonic(note.tpc).is_some()
    })
}

/// Extends a stored hypothesis over every slice after its own up to `index`, scoring each as the search would
/// have, and stores the result, which reads the slice `index`.
fn bring_up(
    layers: &mut Layers,
    (slices, index): (&[Slice], usize),
    hypothesis: KeyHypothesisId,
    rules: &RuleSet,
) -> KeyHypothesisId {
    let mut last = hypothesis;
    let first = layers.chord_hypothesis_of(hypothesis).reads as usize + 1;
    for slice in first..=index {
        last = extend_stored(layers, (slices, slice), last, rules);
    }
    last
}

/// Extends a stored hypothesis by one slice, as the search would have, and stores the result.
fn extend_stored(
    layers: &mut Layers,
    (slices, slice): (&[Slice], usize),
    hypothesis: KeyHypothesisId,
    rules: &RuleSet,
) -> KeyHypothesisId {
    let key_hypothesis = *layers.key.get(hypothesis);
    let chord_hypothesis = *layers.chord.get(key_hypothesis.reads);
    let segment = chord_hypothesis.unit;
    let reading = Reading { chord: segment.chord, function: key_hypothesis.unit };
    let context = ChordSliceContext::at(slices, slice, segment.chord, false)
        .over(segment.held_bass)
        .after_hearing(segment.members_heard);
    let chord_score = chord_hypothesis.score + rules.chord.score_slice(&context);
    let moment = Moment { slices, index: slice, layers };
    let key_fit = rules.key.score_slice(&KeySliceContext::at(moment.heard(), slice, &reading, false));
    let chord_id = layers.chord.push(Hypothesis {
        parent: key_hypothesis.reads,
        previous: chord_hypothesis.previous,
        reads: slice as u32,
        unit: extend_segment(segment, &slices[slice], &moment.bass_memory(), rules),
        score: chord_score,
        admitted: None,
    });
    layers.key.push(Hypothesis {
        parent: hypothesis,
        previous: key_hypothesis.previous,
        reads: chord_id,
        unit: key_hypothesis.unit,
        score: key_hypothesis.score + key_fit,
        admitted: key_hypothesis.admitted,
    })
}
