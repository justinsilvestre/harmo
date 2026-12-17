//! Tests of `harmo::rules::chord::condition`, each hearing a chord from its first slice to a later one.

mod change;
mod stated;
mod unresolved;

use harmo::engine::chord::hooks::{ChordSliceContext, members_sounding};
use harmo::engine::chord::listening::ChordListening;
use harmo::pitch::tpc_from_name;
use harmo::rules::chord::condition::change::Pedal;
use harmo::rules::chord::condition::{Ruled, hear_by};
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::{Chord, Quality};

/// A note of a slice: its spelling, MIDI number, line and whether it is struck with the slice.
pub type Spec = (&'static str, i32, u16, bool);

/// Returns slices that begin at the given times, each with its notes, lowest first, the last lasting a bar.
pub fn slices(specs: &[(f64, &[Spec])]) -> Vec<Slice> {
    let note = |&(name, midi, voice, attacked): &Spec| SliceNote {
        tpc: tpc_from_name(name).unwrap(),
        midi,
        attacked,
        onset_level: 0,
        part: 0,
        voice,
        melody: false,
    };
    let ends: Vec<f64> = specs.iter().skip(1).map(|s| s.0).chain([specs.last().unwrap().0 + 4.0]).collect();
    specs
        .iter()
        .zip(ends)
        .map(|((start, notes), end)| Slice {
            start: *start,
            duration: end - start,
            notes: notes.iter().map(note).collect(),
            measure: 0,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        })
        .collect()
}

pub fn chord(root: &str, quality: Quality) -> Chord {
    Chord::new(tpc_from_name(root).unwrap(), quality)
}

/// Hears a chord whose segment opens at slice `first`, slice by slice up to and including slice `last`.
pub fn hear_through(
    slices: &[Slice],
    chord: Chord,
    first: usize,
    last: usize,
) -> Result<ChordListening, Ruled> {
    hear_through_by(slices, chord, first..=last, Pedal::AnyHeldBass)
}

/// Hears a chord whose segment opens at the first slice of `heard`, slice by slice through the rest, with the
/// test of which held basses are pedals given.
pub fn hear_through_by(
    slices: &[Slice],
    chord: Chord,
    heard: std::ops::RangeInclusive<usize>,
    pedal: Pedal,
) -> Result<ChordListening, Ruled> {
    let (mut listening, mut members_heard) = (ChordListening::default(), 0);
    let first = *heard.start();
    for index in heard {
        members_heard |= members_sounding(chord, &slices[index]);
        let mut context = ChordSliceContext::at(slices, index, chord, index == first);
        context.members_heard = members_heard;
        listening = hear_by(&context, listening, pedal)?;
    }
    Ok(listening)
}
