//! Pruning: which of the hypotheses proposed at a slice the beam keeps,
//! and records of those it drops, with the reason.
//!
//! A hypothesis that is kept always yields a continuation at the next slice,
//! so it can only leave the search by being pruned.
//! A reading that the beam holds for some slice therefore leaves it exactly
//! when pruning drops the last hypotheses that hold it.

use crate::engine::layers::Layers;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::rule::Layer;
use crate::engine::search::near_copies::Recent;
use crate::engine::search::pending::{Pending, PendingChordHypothesisId, PendingKeyHypothesis};
use crate::engine::search::{Config, KeptReading};
use crate::theory::key::Key;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// Why pruning dropped a hypothesis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PruneCause {
    /// Keeping the hypothesis would take a layer past its width (see `Config::width`):
    /// for the top layer, the beam was already full of better hypotheses;
    /// for a lower layer, the hypotheses kept already read as many of its hypotheses as it may hold,
    /// and this hypothesis reads another.
    Width { layer: Layer },
    /// The hypothesis's score falls further below the best than the beam's margin (see `Config::beam_margin`).
    Margin,
}

impl PruneCause {
    pub fn name(self) -> &'static str {
        match self {
            PruneCause::Width { layer: Layer::Key } => "beam_width",
            PruneCause::Width { layer: Layer::Chord } => "chord_hypothesis_width",
            PruneCause::Margin => "beam_margin",
        }
    }
}

/// A hypothesis dropped by pruning at the slice it reached.
#[derive(Clone, Copy, Debug)]
pub struct Pruned {
    /// The hypothesis that it extended or opened after.
    pub parent: KeyHypothesisId,
    /// The last hypothesis of the segment before its last segment, or `KeyHypothesisId::NONE`.
    pub previous: KeyHypothesisId,
    /// The score of its complete interpretation.
    pub score: f32,
    /// Its last segment.
    pub segment: KeySegment,
    /// Its rank (1 = best) among all the hypotheses that competed for the beam at that slice.
    pub rank: usize,
    pub cause: PruneCause,
}

/// How a reading left the beam: the best of the hypotheses that held it, as it was pruned.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Departure {
    /// The reading's rank in the beam one slice earlier.
    pub last_rank: usize,
    /// Its best hypothesis's rank among all the hypotheses that competed for the beam.
    pub competing_rank: usize,
    /// How far that hypothesis's score fell below the best competing hypothesis.
    pub score_gap: f32,
    /// `beam_width`, `chord_hypothesis_width` or `beam_margin`.
    pub cause: &'static str,
}

/// Where the beam is pruned and the reason a hypothesis leaves it is recorded.
pub const PRUNING_CODE: &str = concat!(file!(), ":", line!());

/// Keeps the best of the pending hypotheses, in order,
/// skipping any that would take the beam past its limit of chord hypotheses. The sort is stable,
/// so ties are broken by the order in which the hypotheses were proposed.
/// With `Config::each_key`, the best hypothesis of each key that no hypothesis kept reads is kept beyond
/// the beam's margin and width, whatever its score; with `Config::kept_reading` and `recent`, so is the best
/// hypothesis that reads the slice with the label wanted.
/// Also returns the dropped hypotheses when `Config::record_pruning` is set.
#[track_caller]
pub fn prune(
    pending: &Pending,
    config: &Config,
    recent: Option<&Recent>,
) -> (Vec<PendingKeyHypothesis>, Vec<Pruned>) {
    crate::engine::unscored::touched("beam pruned by score");
    let ranked =
        |(i, h): (usize, &PendingKeyHypothesis)| (pending.score(h), *h, pending.area_starts.get(i).copied());
    let mut ranked: Vec<(f32, PendingKeyHypothesis, Option<u32>)> =
        pending.key.hypotheses.iter().enumerate().map(ranked).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept = Kept::new(config.width(Layer::Key), config.width(Layer::Chord));
    let best = ranked.first().map_or(0.0, |r| r.0);
    let mut dropped = Vec::new();
    let mut forced = config.kept_reading.and_then(|wanted| ForcedReading::new(wanted, recent?));
    for (rank, (score, hypothesis, area)) in ranked.into_iter().enumerate() {
        let judged = match config.beam_margin > 0.0 && best - score > config.beam_margin {
            true => Err(PruneCause::Margin),
            false => kept.judge(&hypothesis),
        };
        let is_forced = forced.as_mut().is_some_and(|force| force.is_first_holder(pending, &hypothesis));
        match judged {
            Ok(()) => kept.add(pending, hypothesis, area),
            Err(_) if is_forced => kept.key_hypotheses.push(hypothesis),
            Err(PruneCause::Width { .. } | PruneCause::Margin)
                if config.each_key && kept.is_new_key(pending, &hypothesis, config, area) =>
            {
                kept.add(pending, hypothesis, area)
            }
            Err(PruneCause::Width { layer: Layer::TOP } | PruneCause::Margin)
                if !config.record_pruning && !config.each_key =>
            {
                break;
            }
            Err(cause) if config.record_pruning => {
                dropped.push(record(pending, &hypothesis, score, rank + 1, cause))
            }
            Err(_) => {}
        }
    }
    (kept.key_hypotheses, dropped)
}

/// Keeps the best of the pending hypotheses at another level of detail than the beam's,
/// as `prune` keeps the beam's, within the limits of `DetailConfig`.
#[track_caller]
pub fn prune_detail(pending: &Pending, config: &Config) -> Vec<PendingKeyHypothesis> {
    crate::engine::unscored::touched("detail pruned by score");
    let mut ranked: Vec<(f32, PendingKeyHypothesis)> =
        pending.detail.hypotheses.iter().map(|h| (pending.score(h), *h)).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept = Kept::new(config.detail.width, config.detail.chord_width);
    for (_, hypothesis) in ranked {
        match kept.judge(&hypothesis) {
            Ok(()) => kept.add(pending, hypothesis, None),
            Err(PruneCause::Width { layer: Layer::TOP }) => break,
            Err(_) => {}
        }
    }
    kept.key_hypotheses
}

/// Keeps the best hypothesis that reads a slice with a label (see `Config::kept_reading`), when pruning
/// would drop it and no hypothesis kept before it reads the slice so.
struct ForcedReading<'a> {
    wanted: KeptReading,
    layers: &'a Layers,
    /// Whether a hypothesis that reads the slice so has been met.
    met: bool,
}

impl<'a> ForcedReading<'a> {
    fn new(wanted: KeptReading, recent: &'a Recent) -> Option<ForcedReading<'a>> {
        (recent.at >= wanted.slice).then_some(ForcedReading { wanted, layers: recent.layers, met: false })
    }

    /// Reports whether the hypothesis, met best first, is the first to read the slice so.
    fn is_first_holder(&mut self, pending: &Pending, hypothesis: &PendingKeyHypothesis) -> bool {
        let is_first = !self.met && self.reads_wanted(pending, hypothesis);
        self.met |= is_first;
        is_first
    }

    fn reads_wanted(&self, pending: &Pending, hypothesis: &PendingKeyHypothesis) -> bool {
        let last = pending.segment(hypothesis);
        let slice = self.wanted.slice;
        let segment = if last.heard.start as usize <= slice {
            Some(last)
        } else {
            let layers = self.layers;
            let mut earlier = layers.key.path_back(hypothesis.previous).map(|h| layers.segment(h));
            earlier.find(|s| s.heard.start as usize <= slice)
        };
        segment.is_some_and(|segment| segment.label() == self.wanted.label)
    }
}

/// The hypotheses kept so far, best first.
struct Kept {
    key_hypotheses: Vec<PendingKeyHypothesis>,
    /// The most hypotheses that may be kept.
    width: usize,
    /// The chord hypotheses that the kept hypotheses read.
    chord_hypotheses: Held<PendingChordHypothesisId>,
    /// The keys of the kept hypotheses' last segments.
    keys: HashSet<Key>,
    /// For each key of the kept hypotheses' last segments, where each of their key areas began,
    /// when it is known (see `Pending::area_starts`).
    areas: HashMap<Key, Vec<u32>>,
}

impl Kept {
    /// Keeps up to `width` hypotheses, reading up to `chord_width` chord hypotheses (zero: no limit).
    fn new(width: usize, chord_width: usize) -> Kept {
        let key_hypotheses = Vec::with_capacity(width);
        let (keys, areas) = (HashSet::new(), HashMap::new());
        Kept { key_hypotheses, width, chord_hypotheses: Held::new(chord_width), keys, areas }
    }

    /// Returns why the hypothesis cannot be kept, if it cannot.
    fn judge(&self, hypothesis: &PendingKeyHypothesis) -> Result<(), PruneCause> {
        if self.key_hypotheses.len() == self.width {
            return Err(PruneCause::Width { layer: Layer::Key });
        }
        if !self.chord_hypotheses.admits(hypothesis.reads) {
            return Err(PruneCause::Width { layer: Layer::Chord });
        }
        Ok(())
    }

    fn add(&mut self, pending: &Pending, hypothesis: PendingKeyHypothesis, area: Option<u32>) {
        self.chord_hypotheses.add(hypothesis.reads);
        self.key_hypotheses.push(hypothesis);
        let segment = pending.segment(&hypothesis);
        self.keys.insert(segment.function.key);
        if let Some(start) = area {
            let starts = self.areas.entry(segment.function.key).or_default();
            if !starts.contains(&start) {
                starts.push(start);
            }
        }
    }

    /// Reports whether the hypothesis is the best of a key that no kept hypothesis reads.
    /// Where the hypothesis's key area start is known (`area`), it is also the best of a key heard from
    /// another start than any kept hypothesis of the key, while fewer than `Config::hearings_per_key` starts
    /// of the key are kept.
    fn is_new_key(
        &self,
        pending: &Pending,
        hypothesis: &PendingKeyHypothesis,
        config: &Config,
        area: Option<u32>,
    ) -> bool {
        let key = pending.segment(hypothesis).function.key;
        match (area, self.areas.get(&key)) {
            (Some(start), Some(starts)) => !starts.contains(&start) && starts.len() < config.hearings_per_key,
            _ => !self.keys.contains(&key),
        }
    }
}

/// Records a dropped hypothesis, given the score of its complete interpretation.
fn record(
    pending: &Pending,
    hypothesis: &PendingKeyHypothesis,
    score: f32,
    rank: usize,
    cause: PruneCause,
) -> Pruned {
    let (parent, previous) = (hypothesis.parent, hypothesis.previous);
    Pruned { parent, previous, score, segment: pending.segment(hypothesis), rank, cause }
}

/// The hypotheses of a lower layer that the kept hypotheses read, and how many the layer may hold.
struct Held<Id> {
    ids: HashSet<Id>,
    /// Zero sets no limit.
    width: usize,
}

impl<Id: Copy + Eq + Hash> Held<Id> {
    fn new(width: usize) -> Held<Id> {
        Held { ids: HashSet::new(), width }
    }

    /// Reports whether a kept hypothesis may read the hypothesis without exceeding the layer's width.
    fn admits(&self, id: Id) -> bool {
        self.width == 0 || self.ids.len() < self.width || self.ids.contains(&id)
    }

    fn add(&mut self, id: Id) {
        self.ids.insert(id);
    }
}
