//! Applies the cadence detector to the key layer's readings: those held at each moment, and the reading ranked first at the end.

use super::detector::{Moment, detect};
use super::judgment::Judgment;
use super::repeats::{FirstEndings, bars_between, first_endings, heard_segments, is_replaced, replaced_by};
use super::standing::prolongs_dominant;
use super::{Cadence, CadenceKind};
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::path::settled_segments;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::heard::lagged_slice;
use crate::score::slicing::Slice;
use std::borrow::Cow;
use std::ops::Range;

/// The fewest bars from the start of the piece, and from the last cadence heard, to a cadence
/// (`cadence.goal_of_passage`).
pub(crate) const GOAL_BARS: usize = 2;

/// Returns the cadences in the readings held at each moment: at each slice, the reading of the best
/// hypothesis of the beam `lag` quarter notes later, as the benchmark reads the reading ranked first at the time.
/// A cadence is kept as it is heard; one that a later cadence replaces under `cadence.goal_of_passage`
/// was still heard until then.
pub fn cadences_now(analysis: &Analysis, slices: &[Slice], lag: f64) -> Vec<Cadence> {
    let mut listener = CadenceListener::default();
    Heard::moments(analysis, slices, lag).filter_map(|heard| listener.hear(&heard, lag)).collect()
}

/// The cadence detector as the listener applies it, moment by moment, to the reading held then: it
/// carries forward the cadences first heard so far and those it has kept as goals of passages.
#[derive(Default)]
pub struct CadenceListener {
    /// The cadences as first heard, before `cadence.restated_beginning` and `cadence.goal_of_passage` apply.
    arrivals: Vec<Arrival>,
    goals: Goals<Judgment>,
    /// The first endings whose later endings have been heard.
    first_endings: FirstEndings,
    /// How many slices have been heard.
    slices_heard: usize,
}

impl CadenceListener {
    /// Hears the moment and returns the cadence heard arriving at its slice, if the reading held `lag`
    /// quarter notes later has one there that `cadence.goal_of_passage` keeps as it is heard.
    pub fn hear(&mut self, heard: &Heard, lag: f64) -> Option<Cadence> {
        let (slices, at) = (heard.slices(), heard.now());
        let new = slices.iter().enumerate().skip(self.slices_heard);
        self.first_endings.extend(new.filter_map(|(later, slice)| Some(slice.replaces_ending?..later)));
        self.slices_heard = slices.len();
        let first_endings = &self.first_endings;
        if let Some(first) = judged_now(heard, first_endings, (NOTHING_HEARD, &[])) {
            let slice = first.cadence().slice;
            self.arrivals.push(Arrival { slice, kind: first.kind, heard_at: slices[slice].start + lag });
        }
        let judgment = judged_now(heard, first_endings, (slices[at].start + lag, &self.arrivals))?;
        let arrival = |judgment: &Judgment| (judgment.cadence().slice, judgment.kind);
        self.goals.hear(judgment, arrival, (slices, first_endings)).map(|judgment| judgment.cadence())
    }
}

/// Judges the moment heard on the reading of the best hypothesis of the latest beam, with the music heard
/// until `heard_until` and the cadences heard before.
fn judged_now(
    heard: &Heard,
    first_endings: &[Range<usize>],
    (heard_until, endings): (f64, &[Arrival]),
) -> Option<Judgment> {
    let (slices, at) = (heard.slices(), heard.now());
    let best = heard.latest_beam()?.first()?;
    let replaced = replaced_by(first_endings, at);
    let segments = recent_segments(heard, best, replaced);
    let segments = if replaced.is_empty() { segments } else { heard_segments(&segments, slices, replaced) };
    let index = segments.iter().position(|s| s.heard.start as usize == at)?;
    detect(&Moment { segments: &segments, index, slices, heard_until, endings })
}

/// Returns the cadences in the reading ranked first at the end, each judged on the segments that begin by `lag` quarter notes
/// after it opens.
pub fn cadences_top(analysis: &Analysis, slices: &[Slice], lag: f64) -> Vec<Cadence> {
    judgments_top(analysis, slices, lag).iter().map(Judgment::cadence).collect()
}

/// Returns the cadences in the reading of a hypothesis heard, judged as `cadences_top` judges the reading
/// ranked first at the end, on the music heard.
pub fn cadences_heard(heard: &Heard, hypothesis: KeyHypothesisId, lag: f64) -> Vec<Cadence> {
    judgments_heard(heard, hypothesis, lag).iter().map(Judgment::cadence).collect()
}

/// Returns the judgments behind `cadences_heard`, in time order, each with the cadences that the same reading
/// may be heard to make in place of it.
pub fn judgments_heard(heard: &Heard, hypothesis: KeyHypothesisId, lag: f64) -> Vec<Judgment> {
    let segments: Vec<KeySegment> =
        heard.segments_of(hypothesis).iter().map(|s| heard.segment(s.hypothesis)).collect();
    judgments_in(&segments, heard.slices(), lag)
}

/// Returns the judgments that `judgments_heard` returns for a reading that goes on along each of `ways`: the segments from
/// the one that opens at the moment heard, `before` being those before it.
pub fn judgments_along(
    before: &[KeySegment],
    ways: &[Vec<KeySegment>],
    slices: &[Slice],
    lag: f64,
) -> Vec<Vec<Judgment>> {
    let Some(first) = ways.first() else { return vec![] };
    // A chord that opened more than the lag before the moment was judged before the ways part.
    let parted = slices[first[0].heard.start as usize].start - lag - 1e-6;
    let bound = slices.partition_point(|slice| slice.start < parted);
    let early = |hearing| judged_within(before, 0..bound, (slices, lag), hearing);
    let early_first = early((NOTHING_HEARD, &[]));
    let early_arrivals = arrivals(&early_first, slices, lag);
    let early = early((f64::INFINITY, &early_arrivals));
    let along = |way: &Vec<KeySegment>| {
        let segments: Vec<KeySegment> = before.iter().chain(way).copied().collect();
        let late = |hearing| judged_within(&segments, bound..usize::MAX, (slices, lag), hearing);
        let first = early_first.iter().cloned().chain(late((NOTHING_HEARD, &[])));
        let endings = arrivals(&first.collect::<Vec<_>>(), slices, lag);
        goals_of_passages(early.iter().cloned().chain(late((f64::INFINITY, &endings))), slices)
    };
    ways.iter().map(along).collect()
}

/// Returns the judgments behind `cadences_top`, in time order.
pub fn judgments_top(analysis: &Analysis, slices: &[Slice], lag: f64) -> Vec<Judgment> {
    let segments: Vec<KeySegment> =
        settled_segments(analysis, slices).iter().map(|s| analysis.layers.segment(s.hypothesis)).collect();
    judgments_in(&segments, slices, lag)
}

pub(super) fn judgments_in(segments: &[KeySegment], slices: &[Slice], lag: f64) -> Vec<Judgment> {
    let endings = arrivals_in(segments, slices, lag);
    let judged = judged_as_heard(segments, slices, lag, (f64::INFINITY, &endings));
    goals_of_passages(judged.into_iter(), slices)
}

/// Judges each moment at which a segment opens as the listener hears the segments then (see `repeats`),
/// on the segments heard `lag` quarter notes later, with the music heard until `heard_until` and the
/// cadences heard before.
fn judged_as_heard(
    segments: &[KeySegment],
    slices: &[Slice],
    lag: f64,
    hearing: (f64, &[Arrival]),
) -> Vec<Judgment> {
    judged_within(segments, 0..usize::MAX, (slices, lag), hearing)
}

/// Judges, as `judged_as_heard` does, the segments that open at the slices `within`.
fn judged_within(
    segments: &[KeySegment],
    within: Range<usize>,
    (slices, lag): (&[Slice], f64),
    hearing: (f64, &[Arrival]),
) -> Vec<Judgment> {
    let mut judged = Vec::new();
    for (heard, opening) in stretches(segments, slices) {
        let opening = opening.filter(|&index| within.contains(&(heard[index].heard.start as usize)));
        judged.extend(opening.filter_map(|index| judged_at(&heard, (index, lag), slices, hearing)));
    }
    judged
}

/// Splits the piece at the start of each later ending, and returns for each stretch the segments as the
/// listener hears them there and the indices, among them, of those that open in the stretch.
fn stretches<'a>(segments: &'a [KeySegment], slices: &[Slice]) -> Vec<(Cow<'a, [KeySegment]>, Range<usize>)> {
    let first_endings = first_endings(slices);
    let starts: Vec<usize> =
        std::iter::once(0).chain(first_endings.iter().map(|ending| ending.end)).collect();
    let stretch = |(count, &from): (usize, &usize)| {
        let to = starts.get(count + 1).copied().unwrap_or(usize::MAX);
        let heard: Cow<[KeySegment]> = match count {
            0 => Cow::Borrowed(segments),
            _ => Cow::Owned(heard_segments(segments, slices, &first_endings[..count])),
        };
        let opening = |bound: usize| heard.partition_point(|s| (s.heard.start as usize) < bound);
        let range = opening(from)..opening(to);
        (heard, range)
    };
    starts.iter().enumerate().map(stretch).collect()
}

/// Returns the cadences of a reading as each is first heard, before `cadence.restated_beginning` and
/// `cadence.goal_of_passage` apply, judged on the segments that begin by `lag` quarter notes after each.
pub fn arrivals_in(segments: &[KeySegment], slices: &[Slice], lag: f64) -> Vec<Arrival> {
    let first = judged_as_heard(segments, slices, lag, (NOTHING_HEARD, &[]));
    arrivals(&first, slices, lag)
}

/// Judges the moment at which segment `index` opens, on the segments heard `lag` quarter notes later,
/// with the music heard until `heard_until` and the cadences heard before.
fn judged_at(
    segments: &[KeySegment],
    (index, lag): (usize, f64),
    slices: &[Slice],
    (heard_until, endings): (f64, &[Arrival]),
) -> Option<Judgment> {
    let horizon = lagged_slice(slices, segments[index].heard.start as usize, lag);
    let heard = segments.partition_point(|s| s.heard.start as usize <= horizon);
    detect(&Moment { segments: &segments[..heard], index, slices, heard_until, endings })
}

/// A time before any music, at which no restatement has been heard: the cadences judged with it are those
/// heard before `cadence.restated_beginning` is applied.
pub(crate) const NOTHING_HEARD: f64 = f64::NEG_INFINITY;

/// A cadence as first heard, before `cadence.restated_beginning` and `cadence.goal_of_passage` apply:
/// the slice on which it arrives, its type, and the time by which the listener has heard it.
#[derive(Clone, Copy, Debug)]
pub struct Arrival {
    pub slice: usize,
    pub kind: CadenceKind,
    pub heard_at: f64,
}

/// Returns the cadences of the judgments as first heard, each heard `lag` quarter notes after it arrives.
fn arrivals(judgments: &[Judgment], slices: &[Slice], lag: f64) -> Vec<Arrival> {
    let arrival = |judgment: &Judgment| {
        let slice = judgment.cadence().slice;
        Arrival { slice, kind: judgment.kind, heard_at: slices[slice].start + lag }
    };
    judgments.iter().map(arrival).collect()
}

/// Returns the times at which the cadences heard by `time` arrive, among those `cadence.goal_of_passage`
/// keeps when only they have been heard: a later cadence that has not yet sounded cannot replace one.
pub(super) fn endings_heard_by(arrivals: &[Arrival], slices: &[Slice], time: f64) -> Vec<f64> {
    let heard = arrivals.iter().take_while(|arrival| arrival.heard_at <= time + 1e-6);
    let kept = kept_goals(heard, |arrival| (arrival.slice, arrival.kind), slices);
    kept.iter().map(|arrival| slices[arrival.slice].start).collect()
}

/// Returns the arrivals of the half cadences heard by `time`, among those `endings_heard_by` keeps.
pub(super) fn half_cadences_heard_by(arrivals: &[Arrival], slices: &[Slice], time: f64) -> Vec<f64> {
    let heard = arrivals.iter().take_while(|arrival| arrival.heard_at <= time + 1e-6);
    let kept = kept_goals(heard, |arrival| (arrival.slice, arrival.kind), slices);
    let halves = kept.iter().filter(|arrival| arrival.kind == CadenceKind::Half);
    halves.map(|arrival| slices[arrival.slice].start).collect()
}

/// Returns the segments of the hypothesis ending at `last` in time order, from the third segment before
/// the slice heard now to the latest, and further back while the earlier segments prolong a dominant, so that a
/// standing on the dominant can be followed back to its half cadence.
/// The segments of the first endings that the listener has heard replaced do not count.
fn recent_segments(heard: &Heard, last: KeyHypothesisId, replaced: &[Range<usize>]) -> Vec<KeySegment> {
    let at = heard.now();
    let mut segments = Vec::new();
    let mut earlier = 0;
    for hypothesis in heard.path_back(last) {
        let segment = heard.segment(hypothesis);
        let start = segment.heard.start as usize;
        earlier += usize::from(start < at && !is_replaced(replaced, start));
        segments.push(segment);
        if earlier >= 3 && !prolongs_own_dominant(&segment) {
            break;
        }
    }
    segments.reverse();
    segments
}

/// Returns whether the segment prolongs the dominant of its own key (see `prolongs_dominant`).
pub(super) fn prolongs_own_dominant(segment: &KeySegment) -> bool {
    prolongs_dominant(segment, segment.function.key)
}

/// Keeps the cadences that are goals of passages (`cadence.goal_of_passage`): none within the first
/// bars of the piece or within as many bars of the last cadence kept.
fn goals_of_passages(judgments: impl Iterator<Item = Judgment>, slices: &[Slice]) -> Vec<Judgment> {
    kept_goals(judgments, |judgment| (judgment.cadence().slice, judgment.kind), slices)
}

/// Returns every cadence that `goals_of_passages` keeps at the moment it is heard, in order, including
/// those that a later cadence replaces: a cadence is heard as a goal until the one that replaces it sounds.
#[cfg(test)]
fn goals_as_heard<T: Clone>(
    cadences: impl Iterator<Item = T>,
    arrival: impl Fn(&T) -> (usize, CadenceKind),
    slices: &[Slice],
) -> Vec<T> {
    let (mut goals, first_endings) = (Goals::default(), first_endings(slices));
    cadences.filter_map(|cadence| goals.hear(cadence, &arrival, (slices, &first_endings))).collect()
}

/// The cadences heard so far as goals of passages (`cadence.goal_of_passage`), each kept as it is heard.
struct Goals<T> {
    heard: Vec<T>,
}

impl<T> Default for Goals<T> {
    fn default() -> Goals<T> {
        Goals { heard: Vec::new() }
    }
}

impl<T: Clone> Goals<T> {
    /// Hears the next cadence, in order of arrival, and returns it if it is heard as a goal.
    fn hear(
        &mut self,
        cadence: T,
        arrival: impl Fn(&T) -> (usize, CadenceKind),
        (slices, first_endings): (&[Slice], &[Range<usize>]),
    ) -> Option<T> {
        let replaced = replaced_by(first_endings, arrival(&cadence).0);
        let last = last_heard(&self.heard, &arrival, replaced).map(|index| arrival(&self.heard[index]));
        is_goal(last, arrival(&cadence), slices, replaced)?;
        self.heard.push(cadence.clone());
        Some(cadence)
    }
}

/// Keeps the cadences that `goals_of_passages` keeps, given the slice on which each arrives and its type.
/// A cadence within the bars of the last one kept replaces it when it closes more strongly, since the
/// passage then reaches its goal only with the later cadence. A cadence in a later ending follows, as the
/// listener hears it, the cadences before the first ending, and one that replaces such a cadence leaves it
/// in place when a cadence of the first ending came after it, since it was heard as a goal before the repeat.
fn kept_goals<T>(
    cadences: impl Iterator<Item = T>,
    arrival: impl Fn(&T) -> (usize, CadenceKind),
    slices: &[Slice],
) -> Vec<T> {
    let first_endings = first_endings(slices);
    let mut kept: Vec<T> = Vec::new();
    for cadence in cadences {
        let replaced = replaced_by(&first_endings, arrival(&cadence).0);
        let last = last_heard(&kept, &arrival, replaced);
        let is_latest = last.is_some() && last == kept.len().checked_sub(1);
        match is_goal(last.map(|index| arrival(&kept[index])), arrival(&cadence), slices, replaced) {
            Some(Goal::Replacing) if is_latest => *kept.last_mut().unwrap() = cadence,
            Some(_) => kept.push(cadence),
            None => {}
        }
    }
    kept
}

/// Returns the index of the last cadence that the listener hears before a later one: the last that lies in
/// none of the first endings that the later one's ending has replaced.
fn last_heard<T>(
    cadences: &[T],
    arrival: impl Fn(&T) -> (usize, CadenceKind),
    replaced: &[Range<usize>],
) -> Option<usize> {
    cadences.iter().rposition(|cadence| !is_replaced(replaced, arrival(cadence).0))
}

/// How a cadence that `cadence.goal_of_passage` keeps relates to the last one kept.
enum Goal {
    /// It ends a passage of its own.
    New,
    /// It replaces the last one kept, which it follows within the bars and closes more strongly.
    Replacing,
}

/// Returns whether `cadence.goal_of_passage` keeps a cadence arriving at `arrival`, given the last cadence
/// kept, and how; `None` when it does not.
fn is_goal(
    last: Option<(usize, CadenceKind)>,
    (slice, kind): (usize, CadenceKind),
    slices: &[Slice],
    replaced: &[Range<usize>],
) -> Option<Goal> {
    let measure = slices[slice].measure;
    let since = last.map_or(measure, |(last, _)| bars_between(slices, replaced, last, slice));
    if since >= GOAL_BARS {
        Some(Goal::New)
    } else if last.is_some_and(|(_, last_kind)| supersedes(kind, last_kind)) {
        Some(Goal::Replacing)
    } else {
        None
    }
}

/// How strongly a cadence closes: a perfect authentic cadence most, then an imperfect one, then a half
/// or deceptive cadence, which leave the passage open.
fn supersedes(later: CadenceKind, earlier: CadenceKind) -> bool {
    use CadenceKind::*;
    matches!((earlier, later), (Iac, Pac) | (Deceptive, Pac) | (Deceptive, Iac))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::key::{Key, Mode};

    fn slice_in(measure: usize) -> Slice {
        Slice {
            start: measure as f64,
            duration: 1.0,
            notes: vec![],
            measure,
            metric_level: 4,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        }
    }

    /// Returns the measures of the cadences kept from perfect authentic cadences arriving in the given measures.
    fn kept_in(measures: &[usize]) -> Vec<usize> {
        let kinds: Vec<(usize, CadenceKind)> = measures.iter().map(|&m| (m, CadenceKind::Pac)).collect();
        kept_kinds(&kinds).iter().map(|&(measure, _)| measure).collect()
    }

    /// Returns the cadences kept from cadences of the given types arriving in the given measures.
    fn kept_kinds(cadences: &[(usize, CadenceKind)]) -> Vec<(usize, CadenceKind)> {
        let slices: Vec<Slice> = (0..8).map(slice_in).collect();
        let key = Key::new(0, Mode::Major);
        let cadences = cadences.iter().map(|&(slice, kind)| Cadence { slice, kind, key });
        kept_goals(cadences, |c| (c.slice, c.kind), &slices).iter().map(|c| (c.slice, c.kind)).collect()
    }

    #[test]
    fn a_cadence_in_a_second_ending_a_bar_after_the_first_endings_is_heard() {
        let mut slices: Vec<Slice> = (0..8).map(slice_in).collect();
        slices[5].replaces_ending = Some(4);
        let key = Key::new(0, Mode::Major);
        let cadences = [2, 4, 5].map(|slice| Cadence { slice, kind: CadenceKind::Pac, key });
        let kept = kept_goals(cadences.into_iter(), |c| (c.slice, c.kind), &slices);
        assert_eq!(kept.iter().map(|c| c.slice).collect::<Vec<_>>(), vec![2, 4, 5]);
    }

    #[test]
    fn a_perfect_cadence_soon_after_an_imperfect_one_replaces_it() {
        let kept = kept_kinds(&[(2, CadenceKind::Iac), (3, CadenceKind::Pac)]);
        assert_eq!(kept, vec![(3, CadenceKind::Pac)]);
    }

    #[test]
    fn a_cadence_that_a_later_one_replaces_was_heard_until_then() {
        let slices: Vec<Slice> = (0..8).map(slice_in).collect();
        let cadences = [(2, CadenceKind::Iac), (3, CadenceKind::Pac)];
        assert_eq!(goals_as_heard(cadences.into_iter(), |&c| c, &slices), cadences.to_vec());
    }

    #[test]
    fn a_perfect_cadence_soon_after_a_half_cadence_does_not_replace_it() {
        let kept = kept_kinds(&[(2, CadenceKind::Half), (3, CadenceKind::Pac)]);
        assert_eq!(kept, vec![(2, CadenceKind::Half)]);
    }

    #[test]
    fn a_cadence_within_two_bars_of_the_last_is_not_heard() {
        assert_eq!(kept_in(&[2, 3, 4]), vec![2, 4]);
    }

    #[test]
    fn no_cadence_is_heard_in_the_first_two_bars() {
        assert_eq!(kept_in(&[1, 2]), vec![2]);
    }
}
