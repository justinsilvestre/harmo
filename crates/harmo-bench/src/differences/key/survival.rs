//! Whether a hypothesis that hears the analyst's key survives in the beam,
//! for every frame on which the reading ranked first at the end has the key wrong.
//!
//! The reading ranked first at the end can only read a slice in the analyst's key if some hypothesis at the end does,
//! and a hypothesis's reading of a slice is fixed when the slice is heard.
//! So each wrong frame meets one of four fates:
//! no hypothesis in the beam after its slice reads it in the analyst's key (never held);
//! the descendants of those that do are all pruned while the reading ranked first at the end is still wrong
//! (pruned in the error) or after it is right again (pruned after the error);
//! or one lasts to the end and loses on score (outscored).
//! The same fates are also found for each run of wrong frames as a whole,
//! read in the analyst's key by one line of descent.

use crate::differences::descent::{Death, Descent, death};
use crate::differences::error_kind::ErrorKind;
use crate::differences::gap_trajectory::{Trajectory, follow};
use crate::differences::key::onset::key_rank;
use crate::differences::piece::context::PieceContext;
use crate::quantiles::{Quantiles, quantiles};
use harmo::engine::model::KeyHypothesisId;
use harmo::heard::lagged_slice;
use harmo::score::frames::FRAME;
use harmo::theory::key::Key;
use serde::Serialize;
use std::collections::BTreeMap;

/// The frames of one fate, and what is known about how they met it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct FateTally {
    pub frames: u64,
    /// For pruned fates, the frames whose last hypothesis the limit on chord hypotheses dropped.
    pub chord_limit: u64,
    /// For pruned fates, the score gap below the best when the last hypothesis was dropped;
    /// for outscored frames, the gap of the hypothesis ranked first at the end holding the key. One per frame.
    #[serde(skip)]
    pub gaps: Vec<f64>,
    /// For pruned fates, quarter notes from the frame (or the run's end) to the drop. One per frame.
    #[serde(skip)]
    pub lives: Vec<f64>,
    /// The gap below the best of the best hypothesis holding the key at the stretch's last slice:
    /// the frame's own, or the run's last. One per frame.
    #[serde(skip)]
    pub held_gaps: Vec<f64>,
    /// For pruned fates, the dropped hypothesis's gap below the first-ranked reading's hypothesis. One per frame.
    #[serde(skip)]
    pub death_top_gaps: Vec<f64>,
    pub gap: Option<Quantiles>,
    pub life: Option<Quantiles>,
    pub held_gap: Option<Quantiles>,
    pub death_top_gap: Option<Quantiles>,
}

impl FateTally {
    fn add(&mut self, frames: u64, gap: Option<f64>, life: Option<f64>, death: Option<Death>) {
        self.frames += frames;
        self.chord_limit += death.is_some_and(|d| d.is_chord_limit) as u64 * frames;
        for _ in 0..frames {
            self.gaps.extend(gap);
            self.lives.extend(life);
        }
    }

    fn merge(&mut self, other: &FateTally) {
        self.frames += other.frames;
        self.chord_limit += other.chord_limit;
        self.gaps.extend_from_slice(&other.gaps);
        self.lives.extend_from_slice(&other.lives);
        self.held_gaps.extend_from_slice(&other.held_gaps);
        self.death_top_gaps.extend_from_slice(&other.death_top_gaps);
    }

    fn finish(&mut self) {
        self.gap = quantiles(&self.gaps);
        self.life = quantiles(&self.lives);
        self.held_gap = quantiles(&self.held_gaps);
        self.death_top_gap = quantiles(&self.death_top_gaps);
    }
}

/// Fates by name, for frames and for whole wrong runs, each split by sustained and brief errors.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SurvivalTally {
    pub frames: BTreeMap<String, FateTally>,
    pub runs: BTreeMap<String, FateTally>,
    /// The gap of the best hypothesis holding the analyst's key below the first-ranked reading's,
    /// over the quarter notes after each wrong frame, by sustained or brief error and by relation.
    pub trajectories: BTreeMap<String, Trajectory>,
}

impl SurvivalTally {
    pub fn merge(&mut self, other: &SurvivalTally) {
        for (into, from) in [(&mut self.frames, &other.frames), (&mut self.runs, &other.runs)] {
            for (name, tally) in from {
                into.entry(name.clone()).or_default().merge(tally);
            }
        }
        for (name, trajectory) in &other.trajectories {
            self.trajectories.entry(name.clone()).or_default().merge(trajectory);
        }
    }

    pub fn finish(&mut self) {
        self.frames.values_mut().chain(self.runs.values_mut()).for_each(FateTally::finish);
        self.trajectories.values_mut().for_each(Trajectory::finish);
    }
}

/// A frame where the first-ranked reading's key is wrong: its slice, and the analyst's key.
struct WrongKey {
    frame: usize,
    slice: usize,
    key: Key,
    is_sustained: bool,
    relation: &'static str,
}

/// The hypotheses that read a stretch in the analyst's key, followed through it.
enum Lineage {
    /// Hypotheses in the beam after the stretch's last slice that read all of it in the key.
    Through(Vec<KeyHypothesisId>),
    /// The last such hypotheses were pruned at this slice, before the stretch ended.
    Died { slice: usize, death: Option<Death> },
}

/// Tallies the fates of the frames whose error kind is a key error, with the lag of offered readings.
pub fn tally_key_survival(context: &PieceContext, kinds: &[Option<ErrorKind>], lag: f64) -> SurvivalTally {
    let descent = Descent::of(&context.analysis);
    let top = top_path(context);
    let ancestry = (&descent, &top[..]);
    let wrong = wrong_keys(context, kinds);
    let mut tally = SurvivalTally::default();
    for run in runs(&wrong) {
        let run = &wrong[run];
        let end = (run.last().expect("runs are not empty").frame + 1) as f64 * FRAME;
        let mut followed: Option<(usize, Vec<Option<f64>>)> = None;
        for item in run {
            let held = held_at(context, item.slice, item.key);
            if followed.as_ref().is_none_or(|(slice, _)| *slice != item.slice) {
                followed = Some((item.slice, follow(context, &top, item.slice, held.clone())));
            }
            let gaps = &followed.as_ref().expect("just followed").1;
            let later = lagged_slice(&context.piece.slices, item.slice, lag);
            let is_now_right = key_rank(context, item.slice, later, item.key).is_some_and(|r| r.1 == 0.0);
            let length = if item.is_sustained { "sustained" } else { "brief" };
            for name in [length.to_string(), format!("{length}: {}", item.relation)] {
                let trajectory = tally.trajectories.entry(name).or_default();
                trajectory.add(gaps, 1);
                trajectory.now_right += is_now_right as u64;
            }
            add_fate(&mut tally.frames, context, ancestry, (item, end, &Lineage::Through(held), 1));
        }
        let held = held_through(context, run);
        add_fate(&mut tally.runs, context, ancestry, (&run[0], end, &held, run.len() as u64));
    }
    tally
}

fn wrong_keys(context: &PieceContext, kinds: &[Option<ErrorKind>]) -> Vec<WrongKey> {
    let main = context.main_frames();
    let pick = |frame: usize| match kinds[frame]? {
        ErrorKind::Key { is_sustained, relation } => {
            let (slice, key, relation) = (context.frame_slices[frame], main[frame]?.key, relation.name());
            Some(WrongKey { frame, slice, key, is_sustained, relation })
        }
        _ => None,
    };
    (0..kinds.len()).filter_map(pick).collect()
}

/// Splits wrong frames into runs of consecutive frames.
fn runs(wrong: &[WrongKey]) -> Vec<std::ops::Range<usize>> {
    let mut runs = Vec::new();
    let mut start = 0;
    for index in 1..=wrong.len() {
        if index == wrong.len() || wrong[index].frame != wrong[index - 1].frame + 1 {
            runs.push(start..index);
            start = index;
        }
    }
    runs
}

fn beam(context: &PieceContext, slice: usize) -> Vec<KeyHypothesisId> {
    context.analysis.layers.key.ranking(slice).map(|r| r.iter().collect()).unwrap_or_default()
}

/// The hypotheses in the beam after `slice` that read it in `key`.
fn held_at(context: &PieceContext, slice: usize, key: Key) -> Vec<KeyHypothesisId> {
    let store = &context.analysis.layers.key;
    beam(context, slice).into_iter().filter(|&h| store.get(h).unit.key == key).collect()
}

/// Follows the hypotheses that read every slice of the run in the analyst's key.
fn held_through(context: &PieceContext, run: &[WrongKey]) -> Lineage {
    let store = &context.analysis.layers.key;
    let mut held = held_at(context, run[0].slice, run[0].key);
    if held.is_empty() {
        return Lineage::Through(held);
    }
    let last = run.last().expect("runs are not empty").slice;
    for slice in run[0].slice + 1..=last {
        let key = run.iter().find(|w| w.slice >= slice).map_or(run[0].key, |w| w.key);
        let is_kept =
            |h: &KeyHypothesisId| held.contains(&store.get(*h).parent) && store.get(*h).unit.key == key;
        let next: Vec<KeyHypothesisId> = beam(context, slice).into_iter().filter(is_kept).collect();
        if next.is_empty() {
            return Lineage::Died { slice, death: pruned_death(context, slice, &held, key) };
        }
        held = next;
    }
    Lineage::Through(held)
}

/// The best-ranked hypothesis pruned at `slice` that extends one of `held` in `key`.
fn pruned_death(context: &PieceContext, slice: usize, held: &[KeyHypothesisId], key: Key) -> Option<Death> {
    let analysis = &context.analysis;
    let best = analysis.layers.score(analysis.layers.key.ranking(slice)?.first()?);
    let mut pruned = analysis.pruned.get(slice)?.iter();
    let first = pruned.find(|p| held.contains(&p.parent) && p.segment.function.key == key)?;
    Some(death(first, slice, best))
}

/// How far the best of some hypotheses, all stored at one slice,
/// falls below the first-ranked reading's hypothesis at that slice.
fn gap_below_top(context: &PieceContext, (descent, top): Ancestry, held: &[KeyHypothesisId]) -> Option<f64> {
    let layers = &context.analysis.layers;
    let top = *top.get(descent.slice[held.first()?.0 as usize] as usize)?;
    let best_held = held.iter().map(|&h| layers.score(h)).fold(f32::MIN, f32::max);
    Some((layers.score(top) - best_held) as f64)
}

/// The first-ranked reading's hypothesis at each slice: the hypothesis ranked first at the end and its ancestors.
fn top_path(context: &PieceContext) -> Vec<KeyHypothesisId> {
    let store = &context.analysis.layers.key;
    let Some(&(last, _)) = context.analysis.settled.first() else {
        return Vec::new();
    };
    let linked = |&id: &KeyHypothesisId| Some(store.get(id).parent).filter(|&p| p != KeyHypothesisId::NONE);
    let mut path: Vec<KeyHypothesisId> = std::iter::successors(Some(last), linked).collect();
    path.reverse();
    path
}

/// What became of every hypothesis's descendants, and the first-ranked reading's hypothesis at each slice.
type Ancestry<'a> = (&'a Descent, &'a [KeyHypothesisId]);

fn add_fate(
    into: &mut BTreeMap<String, FateTally>,
    context: &PieceContext,
    ancestry: Ancestry,
    (item, run_end, held, frames): (&WrongKey, f64, &Lineage, u64),
) {
    let (descent, top) = ancestry;
    let length = if item.is_sustained { "sustained" } else { "brief" };
    let held_gap = match held {
        Lineage::Through(held) => gap_below_top(context, ancestry, held),
        Lineage::Died { .. } => None,
    };
    let layers = &context.analysis.layers;
    let mut add = |fate: &str, gap: Option<f64>, life: Option<f64>, death: Option<Death>| {
        let tally = into.entry(format!("{length}: {fate}")).or_default();
        tally.add(frames, gap, life, death);
        tally.held_gaps.extend(held_gap.into_iter().cycle().take(frames as usize));
        let death_gap =
            death.and_then(|d| Some((layers.score(*top.get(d.slice as usize)?) - d.score) as f64));
        tally.death_top_gaps.extend(death_gap.into_iter().cycle().take(frames as usize));
    };
    let slices = &context.piece.slices;
    let onset = item.frame as f64 * FRAME;
    let held = match held {
        Lineage::Died { slice, death } => {
            let life = Some(slices[*slice].start - onset);
            return add("pruned in the error", death.map(|d| d.gap as f64), life, *death);
        }
        Lineage::Through(held) => held,
    };
    let Some(best) = held.iter().max_by_key(|h| (descent.last_slice[h.0 as usize], h.0)) else {
        return add("never held", None, None, None);
    };
    let index = best.0 as usize;
    if descent.last_slice[index] as usize == slices.len() - 1 {
        let best_final = held.iter().map(|h| descent.best_final[h.0 as usize]).fold(f32::MIN, f32::max);
        let top = context.analysis.settled.first().map_or(best_final, |r| r.1);
        return add("outscored", Some((top - best_final) as f64), None, None);
    }
    let dropped = slices[descent.last_slice[index] as usize + 1].start;
    let death = descent.death[index];
    let gap = death.map(|d| d.gap as f64);
    if dropped < run_end {
        add("pruned in the error", gap, Some(dropped - onset), death)
    } else {
        add("pruned after the error", gap, Some(dropped - run_end), death)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrong(frames: &[usize]) -> Vec<WrongKey> {
        let key = Key::parse("C", "major").unwrap();
        let item =
            |&frame: &usize| WrongKey { frame, slice: frame, key, is_sustained: true, relation: "other" };
        frames.iter().map(item).collect()
    }

    #[test]
    fn runs_split_where_frames_stop_being_consecutive() {
        assert_eq!(runs(&wrong(&[3, 4, 5, 9, 10, 20])), vec![0..3, 3..5, 5..6]);
    }
}
