//! Metric strength of positions within a measure.

use super::model::{Measure, Offset};

const EPSILON: f64 = 1e-6;

/// Which short measures are measured from their end, as upbeats to the music after them, rather than from their
/// barline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShortMeasures {
    /// Every short measure is an upbeat.
    #[default]
    Upbeats,
    /// A short measure that the short measure after it completes, and a short last measure, are measured from
    /// their barline: "the incomplete first and last measures add up to one complete measure" (Burstein and
    /// Straus 2016, p. 37), so the first measure of such a pair closes what came before and the second is the
    /// upbeat to what follows. Other short measures are upbeats.
    Paired,
    /// Only the first measure and a short measure that completes the short measure before it are upbeats; every
    /// other short measure is measured from its barline, as one that closes a section before a repeat is.
    OpeningsOnly,
    /// Only a short last measure is measured from its barline, as the source says of the incomplete first and last
    /// measures; every other short measure is an upbeat.
    LastOnly,
}

impl ShortMeasures {
    /// Returns the choice a setting's value names: 0 `Upbeats`, 1 `Paired`, 2 `OpeningsOnly`, 3 `LastOnly`.
    pub fn from_value(value: f64) -> ShortMeasures {
        match value as u8 {
            1 => ShortMeasures::Paired,
            2 => ShortMeasures::OpeningsOnly,
            3 => ShortMeasures::LastOnly,
            _ => ShortMeasures::Upbeats,
        }
    }
}

/// The metric level of a position: 4 = downbeat, 3 = mid-measure beat in duple meters,
/// 2 = other beats, 1 = beat subdivisions, 0 = anything weaker.
/// A short measure is measured from its end, as a pickup is.
pub fn metric_level(measure: &Measure, offset_in_measure: Offset) -> u8 {
    level_of_position(measure, effective_position(measure, offset_in_measure))
}

/// Returns the metric level of a position in measure `index`, a short measure measured from its end only where
/// `short` hears it as an upbeat.
pub fn metric_level_among(measures: &[Measure], index: usize, offset: Offset, short: ShortMeasures) -> u8 {
    let measure = &measures[index];
    match is_upbeat(measures, index, short) {
        true => metric_level(measure, offset),
        false => level_of_position(measure, offset),
    }
}

/// Returns whether measure `index`, if it is short, is heard as an upbeat to the music after it.
fn is_upbeat(measures: &[Measure], index: usize, short: ShortMeasures) -> bool {
    let completes = |first: usize, second: usize| {
        let (first, second) = (&measures[first], &measures[second]);
        is_short(first)
            && is_short(second)
            && (first.duration + second.duration - first.nominal_duration()).abs() < EPSILON
    };
    let is_completed_by_next = index + 1 < measures.len() && completes(index, index + 1);
    let completes_previous = index > 0 && completes(index - 1, index);
    match short {
        ShortMeasures::Upbeats => true,
        ShortMeasures::Paired => index == 0 || !(index + 1 == measures.len() || is_completed_by_next),
        ShortMeasures::OpeningsOnly => index == 0 || completes_previous,
        ShortMeasures::LastOnly => index == 0 || index + 1 < measures.len(),
    }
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
