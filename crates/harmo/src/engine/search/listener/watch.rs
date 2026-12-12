//! A probe's watch on chosen readings of chosen moments as the listener-state search proposes, rules out, merges
//! and holds them (`harmo probe-drops`). It is off unless a probe sets targets, and changes nothing the search does.
//!
//! Each target names a moment (its slice), the last slice at which its readings are judged, and a test of the
//! labels wanted. At each slice from the moment to that last slice, the watch counts what became of the proposed
//! hypotheses that read the moment with a wanted label: ruled out by a chord condition (which), kept from entering
//! as a new chord, ruled out by the opening key or by a key out of play, merged into another state (with how far
//! below its held hypothesis it scored), held (with its place), or left out by the safety stop. At the moment's
//! own slice and those before it back to the target's first slice, it also counts the new readings proposed with
//! the wanted key and chord, and after how many held hypotheses each opens.

use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::moment::Moment;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::theory::label::Label;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// A moment and the labels wanted there.
pub struct Target {
    /// The slice that holds the moment.
    pub at: usize,
    /// The first slice at which new readings of the wanted key and chord are counted.
    pub first: usize,
    /// The last slice watched: where the readings offered are judged.
    pub until: usize,
    /// Whether a label is the reading wanted exactly.
    pub exact: Box<dyn Fn(&Label) -> bool + Send>,
    /// Whether a label has the wanted key and chord, whatever its bass.
    pub loose: Box<dyn Fn(&Label) -> bool + Send>,
}

/// What became of the wanted readings at one slice.
#[derive(Clone, Debug, Default)]
pub struct SliceSeen {
    pub index: usize,
    /// Fates of hypotheses reading the moment exactly as wanted, by name.
    pub exact: BTreeMap<String, usize>,
    /// Fates of hypotheses reading the moment with the wanted key and chord in another inversion, by name.
    pub loose: BTreeMap<String, usize>,
    /// The least deficit at which a hypothesis reading the moment exactly as wanted merged into another state.
    pub merged_deficit: Option<f32>,
    /// The least deficit at which a held history reading the moment exactly as wanted was merged away where a new
    /// reading opened after another history.
    pub opening_merged_deficit: Option<f32>,
    /// The best place among those held of a hypothesis reading the moment exactly as wanted.
    pub held_rank: Option<usize>,
    /// How many were held at the slice.
    pub held: usize,
    /// New readings of the wanted key and chord proposed at the slice, each with the held hypotheses it opened after
    /// and what kept it from opening after the others, by name.
    pub openings: Vec<(String, usize, BTreeMap<String, usize>)>,
}

struct Watch {
    targets: Vec<Target>,
    seen: Vec<Vec<SliceSeen>>,
}

static ON: AtomicBool = AtomicBool::new(false);
static WATCH: Mutex<Option<Watch>> = Mutex::new(None);

/// Starts watching the targets, forgetting any watched before.
pub fn start(targets: Vec<Target>) {
    let seen = targets.iter().map(|_| Vec::new()).collect();
    *WATCH.lock().expect("watch lock") = Some(Watch { targets, seen });
    ON.store(true, Ordering::SeqCst);
}

/// Stops watching and returns what was seen for each target, slice by slice.
pub fn finish() -> Vec<Vec<SliceSeen>> {
    ON.store(false, Ordering::SeqCst);
    WATCH.lock().expect("watch lock").take().map_or_else(Vec::new, |w| w.seen)
}

pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Which of a label's matches a hypothesis has: exactly the reading wanted, or its key and chord only.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Match {
    Exact,
    Loose,
}

/// Returns the segment that a proposed hypothesis assigns to slice `at`.
fn segment_at(pending: &Pending, moment: &Moment, h: &PendingKeyHypothesis, at: usize) -> Option<KeySegment> {
    let own = pending.segment(h);
    if own.heard.start as usize <= at {
        return Some(own);
    }
    let layers = moment.layers;
    if h.previous == KeyHypothesisId::NONE {
        return None;
    }
    layers.key.path_back(h.previous).map(|last| layers.segment(last)).find(|s| s.heard.start as usize <= at)
}

fn with_watch(f: impl FnOnce(&mut Watch)) {
    if let Some(watch) = WATCH.lock().expect("watch lock").as_mut() {
        f(watch);
    }
}

impl Watch {
    /// For each target watched at the slice, the matches of each hypothesis given, in order.
    fn matches(
        &self,
        pending: &Pending,
        moment: &Moment,
        hs: &[PendingKeyHypothesis],
    ) -> Vec<(usize, Vec<Option<Match>>)> {
        let index = moment.index;
        (self.targets.iter().enumerate())
            .filter(|(_, t)| t.at <= index && index <= t.until)
            .map(|(i, t)| {
                let m = hs
                    .iter()
                    .map(|h| {
                        let label = segment_at(pending, moment, h, t.at)?.label();
                        if (t.exact)(&label) {
                            Some(Match::Exact)
                        } else if (t.loose)(&label) {
                            Some(Match::Loose)
                        } else {
                            None
                        }
                    })
                    .collect();
                (i, m)
            })
            .collect()
    }

    fn slice(&mut self, target: usize, index: usize) -> &mut SliceSeen {
        let seen = &mut self.seen[target];
        if seen.last().is_none_or(|s| s.index != index) {
            seen.push(SliceSeen { index, ..SliceSeen::default() });
        }
        seen.last_mut().expect("pushed")
    }

    fn count(&mut self, target: usize, index: usize, m: Match, fate: &str) {
        let s = self.slice(target, index);
        let map = if m == Match::Exact { &mut s.exact } else { &mut s.loose };
        *map.entry(fate.to_string()).or_default() += 1;
    }
}

/// Counts, of the hypotheses `all`, those not in `kept`, under the fate `fate(h)`.
pub fn dropped(
    pending: &Pending,
    moment: &Moment,
    all: &[PendingKeyHypothesis],
    kept: &[PendingKeyHypothesis],
    fate: &dyn Fn(&PendingKeyHypothesis) -> String,
) {
    if !is_on() {
        return;
    }
    let id = |h: &PendingKeyHypothesis| (h.parent, h.previous, h.reads, h.unit);
    let kept: std::collections::HashSet<_> = kept.iter().map(id).collect();
    with_watch(|w| {
        for (target, matches) in w.matches(pending, moment, all) {
            for (h, m) in all.iter().zip(matches) {
                if let Some(m) = m.filter(|_| !kept.contains(&id(h))) {
                    w.count(target, moment.index, m, &fate(h));
                }
            }
        }
    });
}

/// Counts what merging by state did with the hypotheses `stated`, given for each the index of its state among
/// those held (best first) and whether it is the hypothesis held for it; with each held hypothesis's score.
pub fn merged(
    pending: &Pending,
    moment: &Moment,
    stated: &[(PendingKeyHypothesis, usize, bool)],
    held_scores: &[f32],
    held_reads: &[PendingKeyHypothesis],
) {
    if !is_on() {
        return;
    }
    let hs: Vec<PendingKeyHypothesis> = stated.iter().map(|s| s.0).collect();
    with_watch(|w| {
        let held_matches = w.matches(pending, moment, held_reads);
        for (target, matches) in w.matches(pending, moment, &hs) {
            let holder_exact = |rank: usize| {
                held_matches
                    .iter()
                    .find(|(t, _)| *t == target)
                    .is_some_and(|(_, m)| m[rank] == Some(Match::Exact))
            };
            w.slice(target, moment.index).held = held_scores.len();
            for ((h, rank, is_held), m) in stated.iter().zip(matches) {
                let Some(m) = m else { continue };
                if *is_held {
                    w.count(target, moment.index, m, "held");
                    if m == Match::Exact {
                        let s = w.slice(target, moment.index);
                        s.held_rank = Some(s.held_rank.map_or(*rank, |r| r.min(*rank)));
                    }
                } else if holder_exact(*rank) {
                    w.count(target, moment.index, m, "merged into a holder of the reading");
                } else {
                    w.count(target, moment.index, m, "merged into another state");
                    if m == Match::Exact {
                        let deficit = held_scores[*rank] - pending.score(h);
                        let s = w.slice(target, moment.index);
                        s.merged_deficit = Some(s.merged_deficit.map_or(deficit, |d| d.min(deficit)));
                    }
                }
            }
        }
    });
}

/// Returns the label that the stored hypothesis ending at `last` assigns to slice `at`.
fn stored_label(moment: &Moment, last: KeyHypothesisId, at: usize) -> Option<Label> {
    if last == KeyHypothesisId::NONE {
        return None;
    }
    let layers = moment.layers;
    let segment =
        layers.key.path_back(last).map(|h| layers.segment(h)).find(|s| s.heard.start as usize <= at)?;
    Some(segment.label())
}

/// Counts the held histories merged away where a new reading opens after another that leaves the same state: for
/// each parent, the held histories merged into it, with how far below it each led in.
pub fn opening_merges(moment: &Moment, merges: &[(KeyHypothesisId, Vec<(KeyHypothesisId, f32)>)]) {
    if !is_on() || merges.iter().all(|(_, m)| m.is_empty()) {
        return;
    }
    with_watch(|w| {
        let index = moment.index;
        for t in 0..w.targets.len() {
            let (at, until) = (w.targets[t].at, w.targets[t].until);
            if index <= at || index > until {
                continue;
            }
            let exact =
                |h: KeyHypothesisId| stored_label(moment, h, at).is_some_and(|l| (w.targets[t].exact)(&l));
            let mut found: Vec<(&str, f32)> = Vec::new();
            for (parent, merged) in merges.iter().filter(|(_, m)| !m.is_empty()) {
                let parent_exact = exact(*parent);
                for &(_, deficit) in merged.iter().filter(|(h, _)| exact(*h)) {
                    let fate = if parent_exact {
                        "opening-merged into a holder"
                    } else {
                        "opening-merged into another"
                    };
                    found.push((fate, deficit));
                }
            }
            for (fate, deficit) in found {
                w.count(t, index, Match::Exact, fate);
                if fate == "opening-merged into another" {
                    let s = w.slice(t, index);
                    s.opening_merged_deficit =
                        Some(s.opening_merged_deficit.map_or(deficit, |d| d.min(deficit)));
                }
            }
        }
    });
}

/// Counts the new readings of a wanted key and chord proposed at the slice: the label it opens with, after how
/// many held hypotheses it opens, and what kept it from opening after the others.
pub fn opening(moment: &Moment, label: &Label, parents: usize, tested: &BTreeMap<String, usize>) {
    if !is_on() {
        return;
    }
    with_watch(|w| {
        let index = moment.index;
        let wanted: Vec<usize> = (w.targets.iter().enumerate())
            .filter(|(_, t)| t.first <= index && index <= t.at && ((t.loose)(label) || (t.exact)(label)))
            .map(|(i, _)| i)
            .collect();
        for target in wanted {
            let text = format!("{}: {} {}", label.key.name(), label.figure(), label.inversion);
            w.slice(target, index).openings.push((text, parents, tested.clone()));
        }
    });
}
