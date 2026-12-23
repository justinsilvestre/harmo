//! Metric strength of positions within a measure.

use super::model::{Measure, Offset};

const EPSILON: f64 = 1e-6;

/// The metric level of a position: 4 = downbeat, 3 = mid-measure beat in duple meters,
/// 2 = other beats, 1 = beat subdivisions, 0 = anything weaker.
/// The position counts from the start of the full measure (see `first_position`).
pub fn metric_level(measure: &Measure, position: Offset) -> u8 {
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

/// The metric levels of the beats and of the parts of beats (level 1 and above) that lie between two positions of a
/// full measure, both left out, in order.
pub fn levels_between(measure: &Measure, from: Offset, to: Offset) -> Vec<u8> {
    let (beat, _) = beat_unit(measure);
    let part = if is_compound(measure) { beat / 3.0 } else { beat / 2.0 };
    let first = ((from + EPSILON) / part).floor() as i64 + 1;
    (first..)
        .map(|index| index as f64 * part)
        .take_while(|&position| position < to - EPSILON)
        .map(|position| metric_level(measure, position))
        .collect()
}

/// Returns the position in its full measure at which a measure begins: 0, or later for a pickup, which lacks the
/// beginning of its measure.
pub fn first_position(measures: &[Measure], index: usize) -> Offset {
    if is_pickup(measures, index) { shortfall(&measures[index]) } else { 0.0 }
}

/// Reports whether a short measure lacks its beginning rather than its end: the first measure of the piece, or one that
/// completes the short measure before it, as after a repeat sign within a measure. A measure cut short to complete a
/// pickup, as the last one often is, begins on its downbeat: "Taken together, the incomplete first and last measures add
/// up to one complete measure" (Burstein and Straus 2016, p. 37).
fn is_pickup(measures: &[Measure], index: usize) -> bool {
    if shortfall(&measures[index]) < EPSILON {
        return false;
    }
    let before = measures[..index].iter().rposition(|measure| measure.duration > EPSILON);
    before.is_none_or(|before| {
        let is_completed = (shortfall(&measures[before]) - measures[index].duration).abs() < EPSILON;
        is_completed && !is_pickup(measures, before)
    })
}

/// How far a measure falls short of the length its time signature gives.
fn shortfall(measure: &Measure) -> Offset {
    (measure.nominal_duration() - measure.duration).max(0.0)
}

fn is_compound(measure: &Measure) -> bool {
    measure.beat_type >= 8 && measure.beats.is_multiple_of(3) && measure.beats > 3
}

/// Returns the length of the measure's beat in quarter notes: a dotted quarter in 6/8, for example.
pub fn beat_length(measure: &Measure) -> Offset {
    beat_unit(measure).0
}

/// Returns the beat length in quarter notes and the number of beats per measure.
fn beat_unit(measure: &Measure) -> (Offset, u32) {
    let unit = 4.0 / measure.beat_type as f64;
    if is_compound(measure) { (unit * 3.0, measure.beats / 3) } else { (unit, measure.beats) }
}

fn is_multiple(position: Offset, unit: Offset) -> bool {
    let ratio = position / unit;
    (ratio - ratio.round()).abs() < EPSILON
}
