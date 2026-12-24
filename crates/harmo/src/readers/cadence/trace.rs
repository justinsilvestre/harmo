//! The trace of a cadence: the `cadence.*` rules that decided it, each with what it found.

use super::CadenceKind;
use super::chords::{begins_alone, closing_soprano, is_perfect};
use super::detector::LONE_BEGINNING;
use super::half::is_in_next_group;
use super::judgment::{Judgment, Role};
use super::meter::{ArrivalMeter, STRONG_BEAT, authentic_meter, dominant_level, level};
use super::repeats::{bars_between, first_endings, is_replaced, replaced_by};
use super::rules::{
    APPROACH_IN_KEY, ARRIVAL_METER, AUTHENTIC_ARRIVAL, CADENTIAL_DOMINANT, DECEPTIVE_ARRIVAL,
    GOAL_OF_PASSAGE, HALF_ARRIVAL, LATER_ENDING, LONE_ARRIVAL, MELODIC_CLOSURE, PROLONGED_TONIC,
    RESTATED_BEGINNING, SUSPENDED_ARRIVAL,
};
use crate::engine::model::KeySegment;
use crate::pitch::tpc_name;
use crate::readers::Finding;
use crate::score::slicing::Slice;

/// Returns the trace of each cadence of a reading, given in time order as the reader keeps them,
/// ending with what `cadence.goal_of_passage` found since the cadence before.
/// The cadence before is the last one heard before it: one in a first ending that a later ending has
/// replaced does not count, nor do the bars of that first ending.
pub fn trace_cadences(judgments: &[Judgment], slices: &[Slice]) -> Vec<Vec<Finding>> {
    let first_endings = first_endings(slices);
    let slice = |judgment: &Judgment| judgment.cadence().slice;
    let traced = |(index, judgment): (usize, &Judgment)| {
        let replaced = replaced_by(&first_endings, slice(judgment));
        let before = judgments[..index].iter().rev().find(|j| !is_replaced(replaced, slice(j)));
        let since = before.map(|before| bars_between(slices, replaced, slice(before), slice(judgment)));
        let mut findings = trace(judgment, slices);
        findings.push(goal_of_passage(since, slices[slice(judgment)].measure));
        findings
    };
    judgments.iter().enumerate().map(traced).collect()
}

/// Returns what each rule that decided the judgment found, in the order the detector applies them.
pub fn trace(judgment: &Judgment, slices: &[Slice]) -> Vec<Finding> {
    let mut findings: Vec<Finding> = later_ending(judgment, slices).into_iter().collect();
    findings.extend(trace_rules(judgment, slices));
    findings
}

/// What `cadence.later_ending` finds when the judgment read chords from before a first ending that the
/// arrival's later ending replaces.
fn later_ending(judgment: &Judgment, slices: &[Slice]) -> Option<Finding> {
    let first_endings = first_endings(slices);
    let arrival = judgment.arrival().heard.start as usize;
    let earliest = judgment.chords.iter().map(|chord| chord.segment.heard.start as usize).min()?;
    let replaced = replaced_by(&first_endings, arrival);
    let crossed = replaced.iter().rev().find(|ending| earliest < ending.start)?;
    let found = format!(
        "the ending at {:.2} follows the music before the first ending at {:.2}, in place of it",
        slices[crossed.end].start, slices[crossed.start].start
    );
    Some(finding(LATER_ENDING.id, found))
}

fn trace_rules(judgment: &Judgment, slices: &[Slice]) -> Vec<Finding> {
    let arrival = judgment.arrival();
    let Some(dominant) = judgment.chord(Role::Dominant) else {
        return half(judgment, slices, "neither resolved nor given a seventh in what is heard");
    };
    let key = judgment.key.name();
    let six_four = judgment.chord(Role::CadentialSixFour);
    let before = six_four.or(judgment.chord(Role::Preceding)).map_or("no chord heard".into(), describe);
    let mut findings = vec![
        finding(CADENTIAL_DOMINANT.id, describe(dominant)),
        finding(
            PROLONGED_TONIC.id,
            format!("before the dominant, {before}, not the root-position tonic of {key}"),
        ),
        finding(APPROACH_IN_KEY.id, approach(judgment)),
    ];
    if judgment.kind == CadenceKind::Deceptive {
        findings.push(finding(DECEPTIVE_ARRIVAL.id, format!("{}, in place of the tonic", describe(arrival))));
    } else if let Some(resolution) = judgment.chord(Role::Resolution) {
        let found =
            format!("{}, the tonic in the bass, resolving to {}", describe(arrival), describe(resolution));
        findings.push(finding(SUSPENDED_ARRIVAL.id, found));
        findings.push(finding(MELODIC_CLOSURE.id, melodic_closure(judgment, slices)));
    } else {
        findings.push(finding(AUTHENTIC_ARRIVAL.id, describe(arrival)));
        findings.push(finding(MELODIC_CLOSURE.id, melodic_closure(judgment, slices)));
    }
    findings.push(finding(ARRIVAL_METER.id, arrival_meter(slices, arrival, dominant)));
    findings
}

/// Describes why the meter allows an authentic or deceptive cadence's arrival after its dominant.
fn arrival_meter(slices: &[Slice], arrival: &KeySegment, dominant: &KeySegment) -> String {
    match authentic_meter(slices, arrival, dominant) {
        Some(ArrivalMeter::Fermata) => {
            "the arrival is under a fermata, which takes it out of the meter".into()
        }
        _ => {
            let levels = (level(slices, arrival), dominant_level(slices, dominant));
            meter(levels, "the arrival", "the dominant")
        }
    }
}

/// Describes the chord from which the dominant (or its six-four) is approached.
fn approach(judgment: &Judgment) -> String {
    let onset =
        if judgment.chord(Role::CadentialSixFour).is_some() { "its six-four" } else { "the dominant" };
    match judgment.chord(Role::Preceding) {
        Some(preceding) => {
            format!("{onset} approached from {}, in {}", describe(preceding), judgment.key.name())
        }
        None => format!("no chord heard before {onset}"),
    }
}

/// Returns the trace of a cadence that a judgment's key reading may make in its place: a half cadence on
/// the dominant of an authentic cadence, which the rules rank below the authentic cadence.
pub fn trace_alternative(judgment: &Judgment, slices: &[Slice]) -> Vec<Finding> {
    half(judgment, slices, "which may end a phrase before the music goes on, in what is heard, to its tonic")
}

fn half(judgment: &Judgment, slices: &[Slice], how: &str) -> Vec<Finding> {
    let arrival = judgment.arrival();
    let onset =
        judgment.chord(Role::CadentialSixFour).map_or((arrival, "the arrival"), |s| (s, "the six-four"));
    let before = judgment.chord(Role::Preceding).expect("a half cadence reads the chord before it");
    let levels = (level(slices, onset.0), level(slices, before));
    let in_meter = finding(ARRIVAL_METER.id, meter(levels, onset.1, "the chord before it"));
    let Some(beginning) = judgment.chord(Role::Beginning) else {
        return vec![finding(HALF_ARRIVAL.id, format!("{}, {how}", describe(arrival))), in_meter];
    };
    let begun = if begins_alone(slices, arrival, beginning) {
        finding(LONE_ARRIVAL.id, format!("{}, after the dominant: {LONE_BEGINNING}", describe(beginning)))
    } else if is_in_next_group(slices, arrival, beginning) {
        let begun =
            format!("{}, after the dominant, belongs to a new group heard to begin", describe(beginning));
        finding(HALF_ARRIVAL.id, begun)
    } else {
        let restated =
            format!("{}, after the dominant, restates music that began a phrase", describe(beginning));
        finding(RESTATED_BEGINNING.id, restated)
    };
    vec![
        finding(
            HALF_ARRIVAL.id,
            format!("{}, going on in what is heard to a chord that begins a phrase", describe(arrival)),
        ),
        begun,
        in_meter,
    ]
}

fn melodic_closure(judgment: &Judgment, slices: &[Slice]) -> String {
    let closing = judgment.chord(Role::Resolution).unwrap_or(judgment.arrival());
    let top = closing_soprano(slices, closing, judgment.key).map_or("none".into(), tpc_name);
    if is_perfect(slices, closing, judgment.key) {
        format!("soprano {top}, the tonic: perfect")
    } else {
        format!("soprano {top}, not the tonic: imperfect")
    }
}

/// Describes where the cadence's final chord (or its six-four) begins in the meter, given its metric level and
/// that of the chord before.
fn meter((onset_level, before_level): (u8, u8), onset: &str, before: &str) -> String {
    if onset_level >= STRONG_BEAT {
        format!("{} begins on a strong beat", onset)
    } else if onset_level > before_level {
        format!("{} begins on a stronger beat than {}", onset, before)
    } else {
        format!("{} begins on a beat as strong as {}'s", onset, before)
    }
}

fn goal_of_passage(bars_since_last: Option<usize>, measure: usize) -> Finding {
    let found = match bars_since_last {
        Some(bars) => format!("{bars} bars after the cadence before"),
        None => format!("the first cadence, {measure} bars into the piece"),
    };
    finding(GOAL_OF_PASSAGE.id, found)
}

/// Describes a segment's chord, its position and its Roman numeral, such as "GMm7 in root position (V7 in C)".
pub fn describe(segment: &KeySegment) -> String {
    let (chord, label) = (segment.heard.chord, segment.label());
    let bass = segment.heard.bass_tpc();
    let position =
        if bass == chord.root { "in root position".to_string() } else { format!("over {}", tpc_name(bass)) };
    let name = format!("{}{}", tpc_name(chord.root), chord.quality.label());
    format!("{name} {position} ({} in {})", label.figure(), label.key.name())
}

fn finding(rule: &'static str, found: String) -> Finding {
    Finding { rule, found }
}
