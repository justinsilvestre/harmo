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
use crate::pitch::Tpc;
use crate::theory::chord::Chord;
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
    /// The hypothesis is a near-copy of one already kept (see `near_copies`).
    NearCopy,
    /// The hypothesis's score falls further below the best than the beam's margin (see `Config::beam_margin`).
    Margin,
}

impl PruneCause {
    pub fn name(self) -> &'static str {
        match self {
            PruneCause::Width { layer: Layer::Key } => "beam_width",
            PruneCause::Width { layer: Layer::Chord } => "chord_hypothesis_width",
            PruneCause::NearCopy => "near_copy",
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
/// Also returns the dropped hypotheses when `Config::record_pruning` is set.
pub fn prune(pending: &Pending, config: &Config) -> (Vec<PendingKeyHypothesis>, Vec<Pruned>) {
    prune_deferring(pending, config, &[], None)
}

/// Prunes as `prune` does, ranking each hypothesis by its score less its deferred charges
/// (see `deferred_charge`), given in the order of the pending hypotheses, or none.
/// The dropped hypotheses keep their own scores.
/// With `Config::near_copies` and `recent`, a hypothesis that is a near-copy of one already kept is dropped;
/// with `Config::each_key` or the plausible margins, the best hypothesis of each key, or chord with its bass,
/// that no hypothesis kept reads is kept beyond the beam's margin and width, whatever its score
/// or while it falls within the plausible margin of the best.
pub fn prune_deferring(
    pending: &Pending,
    config: &Config,
    deferred: &[f32],
    recent: Option<&Recent>,
) -> (Vec<PendingKeyHypothesis>, Vec<Pruned>) {
    let rank_score =
        |(i, h): (usize, &PendingKeyHypothesis)| pending.score(h) - deferred.get(i).copied().unwrap_or(0.0);
    let ranked =
        |ih: (usize, &PendingKeyHypothesis)| (rank_score(ih), *ih.1, pending.area_starts.get(ih.0).copied());
    let mut ranked: Vec<(f32, PendingKeyHypothesis, Option<u32>)> =
        pending.key.hypotheses.iter().enumerate().map(ranked).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept = Kept::new(config.width(Layer::Key), config.width(Layer::Chord));
    let collapse = recent.filter(|_| config.near_copies);
    let reach = match config.each_key {
        true => f32::INFINITY,
        false => config.plausible_key_margin.max(config.plausible_chord_margin),
    };
    let best = ranked.first().map_or(0.0, |r| r.0);
    let mut dropped = Vec::new();
    let mut forced = config.kept_reading.and_then(|wanted| ForcedReading::new(wanted, recent?));
    for (rank, (score, hypothesis, area)) in ranked.into_iter().enumerate() {
        let print = collapse.map(|r| r.print(pending.segment(&hypothesis), hypothesis.previous));
        let judged = match print {
            _ if config.beam_margin > 0.0 && best - score > config.beam_margin => Err(PruneCause::Margin),
            Some(print) if kept.prints.contains(&print) => Err(PruneCause::NearCopy),
            _ => kept.judge(&hypothesis),
        };
        let is_forced = forced.as_mut().is_some_and(|force| force.is_first_holder(pending, &hypothesis));
        match judged {
            Ok(()) => kept.add(pending, hypothesis, print, area),
            Err(_) if is_forced => kept.key_hypotheses.push(hypothesis),
            Err(PruneCause::Width { .. } | PruneCause::Margin)
                if kept.is_plausible(pending, &hypothesis, best - score, config, area) =>
            {
                kept.add(pending, hypothesis, print, area)
            }
            Err(PruneCause::Width { layer: Layer::TOP } | PruneCause::Margin)
                if !config.record_pruning && best - score > reach =>
            {
                break;
            }
            Err(cause) if config.record_pruning => {
                let score = if deferred.is_empty() { score } else { pending.score(&hypothesis) };
                dropped.push(record(pending, &hypothesis, score, rank + 1, cause))
            }
            Err(_) => {}
        }
    }
    let mut key_hypotheses = kept.key_hypotheses;
    if !deferred.is_empty() || reach > 0.0 {
        // The beam is stored best first by the hypotheses' own scores, which every reading reported from it uses.
        key_hypotheses.sort_by(|a, b| pending.score(b).total_cmp(&pending.score(a)));
    }
    (key_hypotheses, dropped)
}

/// Keeps the best of the pending hypotheses at another level of detail than the beam's,
/// as `prune` keeps the beam's, within the limits of `DetailConfig`.
/// With `Config::near_copies`, a near-copy of a hypothesis kept in the beam or already kept here is dropped.
pub fn prune_detail(
    pending: &Pending,
    config: &Config,
    recent: Option<&Recent>,
    beam: &[PendingKeyHypothesis],
) -> Vec<PendingKeyHypothesis> {
    let mut ranked: Vec<(f32, PendingKeyHypothesis)> =
        pending.detail.hypotheses.iter().map(|h| (pending.score(h), *h)).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept = Kept::new(config.detail.width, config.detail.chord_width);
    let collapse = recent.filter(|_| config.near_copies);
    let print_of = |h: &PendingKeyHypothesis| collapse.map(|r| r.print(pending.segment(h), h.previous));
    let mut beam_prints: HashSet<u64> = HashSet::new();
    if collapse.is_some() {
        beam_prints.extend(beam.iter().filter_map(print_of));
    }
    for (_, hypothesis) in ranked {
        let print = print_of(&hypothesis);
        if print.is_some_and(|p| beam_prints.contains(&p) || kept.prints.contains(&p)) {
            continue;
        }
        match kept.judge(&hypothesis) {
            Ok(()) => kept.add(pending, hypothesis, print, None),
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
    /// The fingerprints of the kept hypotheses' recent readings, when near-copies are collapsed.
    prints: HashSet<u64>,
    /// The keys, and the chords with their basses, of the kept hypotheses' last segments.
    keys: HashSet<Key>,
    /// For each key of the kept hypotheses' last segments, where each of their key areas began,
    /// when it is known (see `Pending::area_starts`).
    areas: HashMap<Key, Vec<u32>>,
    chords: HashSet<(Chord, Tpc)>,
}

impl Kept {
    /// Keeps up to `width` hypotheses, reading up to `chord_width` chord hypotheses (zero: no limit).
    fn new(width: usize, chord_width: usize) -> Kept {
        let key_hypotheses = Vec::with_capacity(width);
        let (prints, keys, chords) = (HashSet::new(), HashSet::new(), HashSet::new());
        let areas = HashMap::new();
        Kept { key_hypotheses, width, chord_hypotheses: Held::new(chord_width), prints, keys, areas, chords }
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

    fn add(
        &mut self,
        pending: &Pending,
        hypothesis: PendingKeyHypothesis,
        print: Option<u64>,
        area: Option<u32>,
    ) {
        self.chord_hypotheses.add(hypothesis.reads);
        self.key_hypotheses.push(hypothesis);
        self.prints.extend(print);
        let segment = pending.segment(&hypothesis);
        self.keys.insert(segment.function.key);
        if let Some(start) = area {
            let starts = self.areas.entry(segment.function.key).or_default();
            if !starts.contains(&start) {
                starts.push(start);
            }
        }
        self.chords.insert((segment.heard.chord, segment.heard.bass_tpc()));
    }

    /// Reports whether a hypothesis that falls `gap` below the best is the best of a key, or of a chord
    /// with its bass, that no kept hypothesis reads, with `each_key` or within that layer's plausible margin.
    /// Where the hypothesis's key area start is known (`area`), it is also kept as the best of a key heard from
    /// another start than any kept hypothesis of the key, while fewer than `Config::hearings_per_key` starts
    /// of the key are kept.
    fn is_plausible(
        &self,
        pending: &Pending,
        hypothesis: &PendingKeyHypothesis,
        gap: f32,
        config: &Config,
        area: Option<u32>,
    ) -> bool {
        let segment = pending.segment(hypothesis);
        let within = config.each_key || gap <= config.plausible_key_margin;
        let key = segment.function.key;
        let new_key = within
            && match (area, self.areas.get(&key)) {
                (Some(start), Some(starts)) => {
                    !starts.contains(&start) && starts.len() < config.hearings_per_key
                }
                _ => !self.keys.contains(&key),
            };
        let chord = (segment.heard.chord, segment.heard.bass_tpc());
        new_key || (gap <= config.plausible_chord_margin && !self.chords.contains(&chord))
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
