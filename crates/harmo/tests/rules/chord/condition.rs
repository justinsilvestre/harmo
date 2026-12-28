//! Tests of `harmo::rules::chord::condition`, each hearing a chord from its first slice to a later one.

mod change;
mod grounds;
mod stated;
mod stray;
mod unresolved;

use harmo::engine::chord::hooks::{ChordSliceContext, members_sounding};
use harmo::engine::chord::listening::ChordListening;
use harmo::pitch::tpc_from_name;
use harmo::rules::chord::condition::{Ruled, RuledBy, hear};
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
            crossed: vec![],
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
    hear_with_grounds(slices, chord, first, last).map_err(|by| by.ruled())
}

/// Hears a chord as `hear_through` does, and returns what the rule that rules it out found.
pub fn hear_with_grounds(
    slices: &[Slice],
    chord: Chord,
    first: usize,
    last: usize,
) -> Result<ChordListening, RuledBy> {
    let (mut listening, mut members_heard) = (ChordListening::default(), 0);
    for index in first..=last {
        members_heard |= members_sounding(chord, &slices[index]);
        let mut context = ChordSliceContext::at(slices, index, chord, index == first).from(first);
        context.members_heard = members_heard;
        listening = hear(&context, listening)?;
    }
    Ok(listening)
}
