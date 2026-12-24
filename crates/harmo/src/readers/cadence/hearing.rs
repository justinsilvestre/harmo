//! What one key reading hears at one moment: the cadence it keeps there, or the finding of the rule
//! that kept it from hearing one.

use super::detector::{Moment, judge};
use super::judgment::Judgment;
use super::reader::{GOAL_BARS, arrivals_in, judgments_in, prolongs_own_dominant};
use super::repeats::{bars_between, first_endings, heard_segments, replaced_by};
use super::rules::{AUTHENTIC_ARRIVAL, GOAL_OF_PASSAGE};
use super::trace::describe;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::heard::Heard;
use crate::heard::lagged_slice;
use crate::readers::Finding;
use crate::score::slicing::Slice;

/// Returns the cadence that the reading of `hypothesis` keeps arriving at the slice heard now, judged as
/// `reader::judgments_in` judges it on the music heard by then: the arrival on the segments that begin within
/// `lag` quarter notes of it, and whether it is a goal on all the segments heard. Otherwise returns what the rule
/// that rejected a cadence there found.
pub fn hearing_at(heard: &Heard, hypothesis: KeyHypothesisId, lag: f64) -> Result<Judgment, Finding> {
    let (slices, at, horizon) = (heard.slices(), heard.now(), heard.last());
    let first_endings = first_endings(slices);
    let replaced = replaced_by(&first_endings, at);
    let recent = recent_segments(heard, hypothesis);
    let recent = if replaced.is_empty() { recent } else { heard_segments(&recent, slices, replaced) };
    let judged_through = lagged_slice(slices, at, lag).min(horizon);
    let count = recent.partition_point(|s| s.heard.start as usize <= judged_through);
    let Some(index) = recent.iter().position(|s| s.heard.start as usize == at) else {
        return Err(no_onset(&recent, slices, at));
    };
    let path: Vec<KeySegment> = heard
        .segments_of(hypothesis)
        .iter()
        .map(|s| heard.segment(s.hypothesis))
        .take_while(|s| s.heard.start as usize <= horizon)
        .collect();
    let mut endings = arrivals_in(&path, slices, lag);
    endings.retain(|ending| ending.slice <= at);
    let judgment = judge(&Moment {
        segments: &recent[..count],
        index,
        slices,
        heard_until: f64::INFINITY,
        endings: &endings,
    })?;
    let earlier_in_window = |i: usize| {
        let start = recent[i].heard.start as usize;
        let count = recent.partition_point(|s| s.heard.start as usize <= lagged_slice(slices, start, lag));
        bars_between(slices, replaced, start, at) < GOAL_BARS
            && judge(&Moment {
                segments: &recent[..count],
                index: i,
                slices,
                heard_until: f64::INFINITY,
                endings: &endings,
            })
            .is_ok()
    };
    if !(0..index).any(earlier_in_window) {
        let is_late_enough = slices[at].measure >= GOAL_BARS;
        return if is_late_enough { Ok(judgment) } else { Err(too_soon(&[], slices, at)) };
    }
    let kept = judgments_in(&path, slices, lag);
    if kept.iter().any(|j| j.cadence().slice == at) {
        return Ok(judgment);
    }
    Err(too_soon(&kept, slices, at))
}

/// Returns the hypothesis's segments in time order, back from its latest to three segments before the
/// bars within which `cadence.goal_of_passage` lets an earlier cadence keep one at slice `at` from being heard.
/// The earlier cadences there decide whether one at `at` is heard, and the three segments before them
/// are as many as a judgment reads before its arrival.
fn recent_segments(heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<KeySegment> {
    let (slices, at) = (heard.slices(), heard.now());
    let window = (slices[at].measure + 1).saturating_sub(GOAL_BARS);
    let mut segments = Vec::new();
    let mut before_window = 0;
    for last in heard.path_back(hypothesis) {
        let segment = heard.segment(last);
        before_window += usize::from(slices[segment.heard.start as usize].measure < window);
        segments.push(segment);
        if before_window >= 3 && !prolongs_own_dominant(&segment) {
            break;
        }
    }
    segments.reverse();
    segments
}

/// What `cadence.authentic_arrival` finds when no chord begins at the moment in the reading: a cadence
/// arrives where its final chord first appears.
fn no_onset(segments: &[KeySegment], slices: &[Slice], at: usize) -> Finding {
    let sounding = segments.iter().rev().find(|s| s.heard.start as usize <= at);
    let found = match sounding {
        Some(segment) => {
            let begun = slices[segment.heard.start as usize].start;
            format!("no chord begins here; {}, begun at {begun:.2}, sounds on", describe(segment))
        }
        None => "no chord begins here".into(),
    };
    Finding::new(AUTHENTIC_ARRIVAL.id, found)
}

/// What `cadence.goal_of_passage` finds when it drops a cadence that the rules hear at slice `at`.
fn too_soon(kept: &[Judgment], slices: &[Slice], at: usize) -> Finding {
    let measure = slices[at].measure;
    let last = kept.iter().map(|j| j.cadence().slice).take_while(|&slice| slice < at).last();
    let found = match last {
        Some(slice) => format!(
            "{} bars after the cadence before, fewer than {GOAL_BARS}",
            measure - slices[slice].measure
        ),
        None => format!("{measure} bars into the piece, fewer than {GOAL_BARS}"),
    };
    Finding::new(GOAL_OF_PASSAGE.id, found)
}
