//! Metric strength of positions within a measure.

use super::model::{Measure, Offset};

const EPSILON: f64 = 1e-6;

/// The metric level of a position: 4 = downbeat, 3 = mid-measure beat in duple meters,
/// 2 = other beats, 1 = beat subdivisions, 0 = anything weaker.
/// A short measure is measured from its end, as a pickup is.
pub fn metric_level(measure: &Measure, offset_in_measure: Offset) -> u8 {
    level_of_position(measure, effective_position(measure, offset_in_measure))
}

/// The metric levels of the beats and of the parts of beats (level 1 and above) that lie between two positions of a
/// measure, both left out, in order.
pub fn levels_between(measure: &Measure, from: Offset, to: Offset) -> Vec<u8> {
    let (beat, _) = beat_unit(measure);
    let part = if is_compound(measure) { beat / 3.0 } else { beat / 2.0 };
    let (from, to) = (effective_position(measure, from), effective_position(measure, to));
    let first = ((from + EPSILON) / part).floor() as i64 + 1;
    (first..)
        .map(|index| index as f64 * part)
        .take_while(|&position| position < to - EPSILON)
        .map(|position| level_of_position(measure, position))
        .collect()
}

fn is_short(measure: &Measure) -> bool {
    measure.nominal_duration() - measure.duration > EPSILON
}

fn level_of_position(measure: &Measure, position: Offset) -> u8 {
    let (beat, beats) = beat_unit(measure);
    let subdivision = if is_compound(measure) { beat / 3.0 } else { beat / 2.0 };
    if is_multiple(position, measure.nominal_duration()) {
        4
    } else if beats % 2 == 0 && beats > 2 && is_multiple(position, measure.nominal_duration() / 2.0) {
        3
    } else if is_multiple(position, beat) {
        2
    } else if is_multiple(position, subdivision) {
        1
    } else {
        0
    }
}

/// Measures positions in a pickup measure from the end, as if the measure were complete.
fn effective_position(measure: &Measure, offset_in_measure: Offset) -> Offset {
    match is_short(measure) {
        true => offset_in_measure + measure.nominal_duration() - measure.duration,
        false => offset_in_measure,
    }
}

/// Reports whether the measure's beats divide in three, whatever note they are written in: the top number of a compound
/// time signature is 6, 9 or 12, and "you must divide the top number of a compound time signature by three to find out
/// how many beats will occur in each measure" (Kostka, Payne and Almén 2023, p. 30).
fn is_compound(measure: &Measure) -> bool {
    has_compound_beats(measure.beats)
}

fn has_compound_beats(beats: u32) -> bool {
    beats.is_multiple_of(3) && beats > 3
}

/// Returns the length of the measure's beat in quarter notes: a dotted quarter in 6/8, a dotted half in 6/4.
pub fn beat_length(measure: &Measure) -> Offset {
    beat_unit(measure).0
}

/// Returns the length of a beat of the time signature `beats`/`beat_type` in quarter notes.
pub fn beat_length_of(beats: u32, beat_type: u32) -> Offset {
    let unit = 4.0 / f64::from(beat_type);
    if has_compound_beats(beats) { unit * 3.0 } else { unit }
}

/// Returns the beat length in quarter notes and the number of beats per measure.
fn beat_unit(measure: &Measure) -> (Offset, u32) {
    let beats = if is_compound(measure) { measure.beats / 3 } else { measure.beats };
    (beat_length_of(measure.beats, measure.beat_type), beats)
}

fn is_multiple(position: Offset, unit: Offset) -> bool {
    let ratio = position / unit;
    (ratio - ratio.round()).abs() < EPSILON
}
