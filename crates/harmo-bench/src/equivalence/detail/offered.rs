//! A reading offered at a moment, judged within every reading of the piece that it can stand in
//! (`offered::contexts`). It holds its label over its stretch, the frames around the moment where that label is
//! offered, and goes on before and after it with any label offered next to it, which holds over its own stretch in
//! turn and goes on in the same way; where nothing is offered, the reading has no label and goes on with what is
//! offered next. What the rules that look at a label's neighbours find in any of those readings is found here at
//! once, so that the verdict is the best that any of them gives: each rule holds of the label where it holds in one
//! of them.
//!
//! The rules that look only at the labels next to the stretch (a brief chord between two statements of another, a
//! cadential six-four and its resolution, a chord written relative to the key it is applied to) try every label
//! offered next to it on each side. The rule of a chord applied to the expert's key nearby looks at every label that
//! some way of going on reaches near the moment. The rule of a change of key placed at another chord follows the
//! ways that stay in the label's key, on each side, as far as the change needs.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use super::Embellishment;
use super::{is_embellishing, is_step_or_held};
use crate::equivalence::pivot::KeyChanges;
use crate::equivalence::six_four::is_dominant_of;
use harmo::pitch::pitch_class;
use harmo::readers::tonicization::tonicized_keys::tonicized_keys;
use harmo::score::frames::LabelRuns;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::is_tonic_six_four;
use harmo::theory::pivot::can_pivot;

/// The first frame and one past the last of a run of frames at which a label is offered.
pub type Run = (usize, usize);

/// A test that a label passes.
type Holds<'f> = &'f dyn Fn(&Label) -> bool;

/// The labels that the ways of going on reach within some frames around a stretch, each with the frames nearest the
/// stretch at which it is reached, and those frames.
type Near = ((usize, usize), Vec<(Label, Reached)>);

/// The latest frame before a stretch and the earliest after it at which a label is reached, if any.
type Reached = (Option<usize>, Option<usize>);

/// A reading offered at a moment: its label over its stretch, within the labels offered at each frame, each once.
pub struct OfferedReading<'a> {
    label: Label,
    start: usize,
    end: usize,
    offered: &'a [Vec<Label>],
    runs: &'a [Vec<Run>],
    tonicized: Vec<Key>,
    resolution: Option<usize>,
    embellishments: Vec<Embellishment>,
    /// The labels reached near the stretch, found when first asked for, with the frames they were found within.
    near: OnceCell<Near>,
}

impl<'a> OfferedReading<'a> {
    /// Returns the reading of `label` over `start..end`, given the labels offered at each frame, each once, and the
    /// run of frames over which each of them is offered (`runs_of`).
    pub fn new(
        label: Label,
        (start, end): (usize, usize),
        (offered, runs): (&'a [Vec<Label>], &'a [Vec<Run>]),
    ) -> OfferedReading<'a> {
        let next_to = |frame: Option<usize>| -> Vec<Option<Label>> {
            match frame.and_then(|frame| offered.get(frame)) {
                Some(labels) if !labels.is_empty() => labels.iter().copied().map(Some).collect(),
                _ => vec![None],
            }
        };
        let (before, after) = (next_to(start.checked_sub(1)), next_to(Some(end)));
        let mut tonicized: Vec<Key> = before.iter().filter_map(|&b| tonicized_after(b, label)).collect();
        tonicized.dedup();
        let resolution = resolution(label, end, (&before, &after));
        let mut embellishments: Vec<Embellishment> = Vec::new();
        let afters: Vec<Label> =
            after.iter().flatten().copied().filter(|a| is_step_or_held(&label, a)).collect();
        for &b in before.iter().flatten().filter(|b| is_step_or_held(b, &label)) {
            let around = |&a: &Label| is_embellishing(&label, &b, &a).then_some([b, a]);
            if let Some(around) = afters.iter().find_map(around) {
                embellishments.push(Embellishment { start, end, inner: label, around });
            }
        }
        OfferedReading {
            label,
            start,
            end,
            offered,
            runs,
            tonicized,
            resolution,
            embellishments,
            near: OnceCell::new(),
        }
    }

    pub fn stretch(&self) -> (usize, usize) {
        (self.start, self.end)
    }

    /// Reports whether the label is written relative to `key` after some label offered before it, as
    /// `tonicized_keys` finds it.
    pub fn tonicizes(&self, key: Key) -> bool {
        self.tonicized.contains(&key)
    }

    /// Returns where the label resolves as a cadential six-four between some labels offered around it, as
    /// `cadential_resolutions` finds it.
    pub fn cadential_resolution(&self) -> Option<usize> {
        self.resolution
    }

    /// Returns the label as an embellishing run between labels offered around it, one for each label before it.
    pub fn embellishments(&self) -> Vec<Embellishment> {
        self.embellishments.clone()
    }

    /// Returns every label that some way of going on reaches from `before` frames before the frame to `after`
    /// frames after it.
    pub fn labels_near(&self, (frame, before, after): (usize, usize, usize)) -> Vec<Label> {
        let (low, high) = (frame.saturating_sub(before), frame + after + 1);
        let window = (self.start.saturating_sub(before), self.end + after);
        let fresh;
        let reached = match self.near.get() {
            Some((cached, reached)) if *cached == window => reached,
            Some(_) => {
                fresh = self.reached(window);
                &fresh
            }
            None => &self.near.get_or_init(|| (window, self.reached(window))).1,
        };
        let near = reached.iter().filter(|(_, (latest, earliest))| {
            latest.is_some_and(|at| at >= low) || earliest.is_some_and(|at| at < high)
        });
        near.map(|(label, _)| *label).chain([self.label]).collect()
    }

    /// Returns every label that some way of going on reaches from `low` up to `high`, each with the latest frame
    /// before the stretch and the earliest after it at which it is reached, if any.
    fn reached(&self, (low, high): (usize, usize)) -> Vec<(Label, Reached)> {
        let mut found: HashMap<Label, Reached> = HashMap::new();
        let mut seen = HashSet::new();
        let mut stack = vec![self.start];
        while let Some(boundary) = stack.pop() {
            let Some(at) = self.label_before(boundary).filter(|&at| at >= low) else { continue };
            for (index, &label) in self.offered[at].iter().enumerate() {
                let latest = &mut found.entry(label).or_default().0;
                *latest = (*latest).max(Some(at));
                let first = self.runs[at][index].0;
                if seen.insert(first) {
                    stack.push(first);
                }
            }
        }
        let mut seen = HashSet::new();
        let mut stack = vec![self.end];
        while let Some(boundary) = stack.pop() {
            let Some(at) = self.label_after(boundary).filter(|&at| at < high) else { continue };
            for (index, &label) in self.offered[at].iter().enumerate() {
                let earliest = &mut found.entry(label).or_default().1;
                *earliest = Some(earliest.map_or(at, |earliest| earliest.min(at)));
                let past = self.runs[at][index].1;
                if seen.insert(past) {
                    stack.push(past);
                }
            }
        }
        found.into_iter().collect()
    }

    /// Reports whether some way of going on makes the same change of key as the expert, as
    /// `JudgedReading::shares_change` finds it in a sequence of labels: one of the two changes before the frame and
    /// the other after it, at most `limit` frames apart, every chord between them, the expert's and the reading's,
    /// common to both keys.
    pub fn shares_change(
        &self,
        (changes, labels): (&KeyChanges, &[Option<Label>]),
        frame: usize,
        limit: usize,
    ) -> bool {
        let Some((expert, entered_from, left_for)) = changes.around(frame) else {
            return false;
        };
        let key = self.label.key;
        let common = |from: Key, to: Key| move |label: &Label| can_pivot(label.chord(), from, to);
        let expert_common = |from: Key, to: Key, (start, end): (usize, usize)| {
            labels[start..end.min(labels.len())].iter().flatten().all(common(from, to))
        };
        // The reading's change lies after the expert's and before `past_last`, or before it and after `before_first`.
        let past_last = expert.end.min(expert.start + limit + 1);
        let before_first = expert.start.max(expert.end.saturating_sub(limit));
        // The expert changes first, into its key at the frame from the reading's; the reading changes later.
        let expert_first = entered_from == Some(key) && {
            let is_common = common(key, expert.key);
            is_common(&self.label)
                && self.end < past_last
                && self.stays_back(key, (&is_common, expert.start))
                && self.leaves_on(key, &is_common, (expert.key, past_last), |end| {
                    expert_common(key, expert.key, (expert.start, end))
                })
        };
        // The reading changes first, into its key from the expert's; the expert changes later.
        let reading_first = left_for == Some(key) && {
            let is_common = common(expert.key, key);
            is_common(&self.label)
                && self.start > before_first
                && self.stays_on(key, &is_common, expert.end)
                && self.enters_back(key, &is_common, (expert.key, before_first), |start| {
                    expert_common(expert.key, key, (start, expert.end))
                })
        };
        expert_first || reading_first
    }

    /// Reports whether some way back from the stretch stays in `key` to a frame before `before`, every label from
    /// `before` on passing `is_common`.
    fn stays_back(&self, key: Key, (is_common, before): (Holds, usize)) -> bool {
        let mut seen = HashSet::new();
        let mut stack = vec![self.start];
        while let Some(boundary) = stack.pop() {
            if boundary < before {
                return true;
            }
            let Some(at) = self.label_before(boundary) else { continue };
            for (index, &label) in self.offered[at].iter().enumerate().filter(|(_, l)| l.key == key) {
                let first = self.runs[at][index].0;
                if (at < before || is_common(&label)) && seen.insert(first) {
                    stack.push(first);
                }
            }
        }
        false
    }

    /// Reports whether some way back from the stretch stays in `key`, every label passing `is_common`, to a frame
    /// after `after` where it enters `key` from a label in `from`, that frame passing `starts`.
    fn enters_back(
        &self,
        key: Key,
        is_common: Holds,
        (from, after): (Key, usize),
        starts: impl Fn(usize) -> bool,
    ) -> bool {
        let mut seen = HashSet::new();
        let mut stack = vec![self.start];
        while let Some(boundary) = stack.pop() {
            let Some(at) = self.label_before(boundary) else { continue };
            for (index, &label) in self.offered[at].iter().enumerate() {
                if label.key != key {
                    if label.key == from && boundary > after && starts(boundary) {
                        return true;
                    }
                    continue;
                }
                let first = self.runs[at][index].0;
                if first > after && is_common(&label) && seen.insert(first) {
                    stack.push(first);
                }
            }
        }
        false
    }

    /// Reports whether some way on from the stretch stays in `key`, every label passing `is_common`, to a frame
    /// before `before` where it leaves `key` for a label in `to`, that frame passing `ends`.
    fn leaves_on(
        &self,
        key: Key,
        is_common: Holds,
        (to, before): (Key, usize),
        ends: impl Fn(usize) -> bool,
    ) -> bool {
        let mut seen = HashSet::new();
        let mut stack = vec![self.end];
        while let Some(boundary) = stack.pop() {
            let Some(at) = self.label_after(boundary) else { continue };
            for (index, &label) in self.offered[at].iter().enumerate() {
                if label.key != key {
                    if label.key == to && at < before && ends(at) {
                        return true;
                    }
                    continue;
                }
                let past = self.runs[at][index].1;
                if past < before && is_common(&label) && seen.insert(past) {
                    stack.push(past);
                }
            }
        }
        false
    }

    /// Reports whether some way on from the stretch stays in `key` past frame `until`, every label before it
    /// passing `is_common`. Where nothing more is offered, the key lasts to the end of the piece.
    fn stays_on(&self, key: Key, is_common: Holds, until: usize) -> bool {
        let count = self.offered.len();
        let mut seen = HashSet::new();
        let mut stack = vec![self.end];
        while let Some(boundary) = stack.pop() {
            let Some(at) = self.label_after(boundary) else {
                if count > until {
                    return true;
                }
                continue;
            };
            if at > until {
                return true;
            }
            for (index, &label) in self.offered[at].iter().enumerate().filter(|(_, l)| l.key == key) {
                if at == until {
                    return true;
                }
                let past = self.runs[at][index].1;
                if is_common(&label) && seen.insert(past) {
                    stack.push(past);
                }
            }
        }
        false
    }

    /// Returns the last frame before `boundary` at which something is offered, if any.
    fn label_before(&self, boundary: usize) -> Option<usize> {
        (0..boundary).rev().find(|&at| !self.offered[at].is_empty())
    }

    /// Returns the first frame from `boundary` on at which something is offered, if any.
    fn label_after(&self, boundary: usize) -> Option<usize> {
        (boundary..self.offered.len()).find(|&at| !self.offered[at].is_empty())
    }
}

/// Returns, for each label offered at each frame, the first frame and one past the last of the run of frames at
/// which it is offered.
pub fn runs_of(offered: &[Vec<Label>]) -> Vec<Vec<Run>> {
    let index_at = |frame: usize| -> HashMap<Label, usize> {
        offered[frame].iter().enumerate().map(|(index, &label)| (label, index)).collect()
    };
    let mut runs: Vec<Vec<Run>> = offered.iter().map(|labels| vec![(0, 0); labels.len()]).collect();
    let mut previous: HashMap<Label, usize> = HashMap::new();
    for frame in 0..offered.len() {
        let current = index_at(frame);
        for (index, label) in offered[frame].iter().enumerate() {
            runs[frame][index].0 = previous.get(label).map_or(frame, |&before| runs[frame - 1][before].0);
        }
        previous = current;
    }
    let mut next: HashMap<Label, usize> = HashMap::new();
    for frame in (0..offered.len()).rev() {
        let current = index_at(frame);
        for (index, label) in offered[frame].iter().enumerate() {
            runs[frame][index].1 = next.get(label).map_or(frame + 1, |&after| runs[frame + 1][after].1);
        }
        next = current;
    }
    runs
}

/// Returns the key that the label is written relative to after `before`, as `tonicized_keys` finds it.
fn tonicized_after(before: Option<Label>, label: Label) -> Option<Key> {
    let labels: Vec<Option<Label>> = before.into_iter().chain([label]).map(Some).collect();
    tonicized_keys(&labels, &LabelRuns::new(&labels)).last().copied().flatten()
}

/// Returns where the label resolves as a cadential six-four, as `cadential_resolutions` finds it, after one of the
/// labels `before` it and before one of those `after` it.
fn resolution(
    label: Label,
    end: usize,
    (before, after): (&[Option<Label>], &[Option<Label>]),
) -> Option<usize> {
    let dominant = pitch_class(label.bass());
    let is_pedal = |b: &Option<Label>| b.is_some_and(|b| pitch_class(b.root) == dominant);
    let resolves = after.iter().flatten().any(|a| is_dominant_of(a, &label));
    (is_tonic_six_four(&label) && resolves && !before.iter().all(is_pedal)).then_some(end)
}
