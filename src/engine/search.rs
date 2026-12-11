//! The engine core:
//! a left-to-right beam search in which every slice either extends the current chord segment
//! or opens a new one with a freshly proposed reading.
//!
//! The search keeps two layers. The chord layer holds chord hypotheses (`ChordHypothesis`),
//! scored by the chord rules alone. The key layer holds key hypotheses (`KeyHypothesis`),
//! each of which reads one chord hypothesis's latest segment in a key
//! and is scored by the key layer's rules alone.
//! Several key hypotheses can share one chord hypothesis. A key hypothesis is a complete
//! interpretation, scored by the sum of its own score and its chord hypothesis's,
//! so the beam holds key hypotheses, and "hypothesis" alone means one of them.
//!
//! The beam at each slice is the set of interpretations a listener might hold at that moment.
//! Hypotheses that open the same reading at the same slice after the same chord hypothesis are one,
//! keeping the best history.

use super::candidate_cut::CandidateCut;
use super::chord_hooks::{ChordHistory, RivalKind};
use super::deferred_charge::{DeferredCharge, deferred_charges};
use super::exits::{chord_close, key_close};
use super::fit::{FitConfig, FitStats, KeyFits, keep_fitting};
use super::key_contexts::KeyHistory;
use super::layers::Layers;
use super::model::KeyHypothesisId;
use super::moment::Moment;
use super::near_copies::{Recent, stretch_starts};
use super::pending::commit;
use super::pruning::{Pruned, prune_deferring, prune_detail};
use super::rule::Layer;
use super::ruleset::RuleSet;
use super::search_step::Search;
use super::search_timing::{SearchPart, SearchTiming, Stopwatch};
use crate::memory::bass::{BASS_HELD, BassMemory};
use crate::memory::pitch::{PITCH, PitchMemory};
use crate::score::slicing::Slice;

#[derive(Clone, Debug)]
pub struct Config {
    /// The most hypotheses kept after each slice, apart from those kept by `each_key`.
    pub beam_width: usize,
    /// How far below the best a hypothesis's score may fall and still be kept, zero setting no margin:
    /// with a margin, the beam keeps every hypothesis within it, up to `beam_width`.
    pub beam_margin: f32,
    /// Whether the beam also keeps, beyond its margin and width, the best hypothesis of each way of hearing a key
    /// that no other hypothesis kept hears, whatever its score: each key with where its key area began,
    /// up to `hearings_per_key` places where it began for each key.
    pub each_key: bool,
    /// With `each_key`, how many places where a key's area began the beam keeps a hypothesis for, per key.
    /// One keeps the best hypothesis of each key alone.
    pub hearings_per_key: usize,
    /// Number of chord hypotheses kept after each slice,
    /// each ranked by the best hypothesis that interprets it.
    /// Zero keeps every chord hypothesis that some kept hypothesis interprets.
    pub chord_hypothesis_width: usize,
    /// Number of new readings, ranked by their fit to the opening slice, considered per slice.
    pub candidate_limit: usize,
    /// Keeps the hypotheses that pruning drops at every slice, with the reason,
    /// for explaining why readings leave the beam.
    pub record_pruning: bool,
    /// Number of chords among the hypotheses that each new reading opens after:
    /// besides the parents found by the rules and by key, the best hypothesis whose last segment
    /// holds each of up to `chord_parents - 1` other chords, counting its bass. One adds none.
    pub chord_parents: usize,
    /// Where a segment opened after a parent with another chord is held: with `Reading`, at the level of the
    /// hypothesis it competes with; with `Detail`, beside the beam at another level of detail.
    /// A segment opened after the best parent in another key is always held as with `Detail`
    /// (see `parents`).
    pub chord_parent_kind: RivalKind,
    /// Number of histories among the hypotheses that each new reading opens after: besides the parents
    /// found otherwise, the best hypothesis that reads the music of the last `history_window` quarter notes
    /// otherwise than each of them, until `history_parents` such readings are represented. One adds none.
    pub history_parents: usize,
    /// How far back, in quarter notes, two hypotheses' readings are compared for `history_parents`.
    pub history_window: f64,
    /// Whether the readings compared for `history_parents` include each segment's key and function,
    /// or only its chord and bass.
    pub history_function: bool,
    /// Where a segment opened after a parent with another history is held, as for `chord_parent_kind`.
    pub history_parent_kind: RivalKind,
    /// A round 35 probe, off at zero: instead of a fixed number of histories, each new reading also opens
    /// after the best hypothesis of every other reading of the recent music (compared as near-copies are,
    /// see `near_copies`) whose lead-in falls no more than this margin below the best parent's.
    pub history_parent_margin: f32,
    /// Off at zero: a new reading also opens after the best hypothesis for each place where its key area
    /// would have begun that its other parents do not hold, among those that hear the last `history_window`
    /// quarter notes as the same chords as the best parent, while its lead-in falls no more than this margin
    /// below the best parent's. Its new segment is held at the best parent's level.
    pub hearing_parent_margin: f32,
    /// Off at zero: records, for each new segment, the hearings of the recent music merged into it there, each
    /// the best of its kind among those whose lead-in falls no more than this margin below the best parent's,
    /// so that readings offered later count them at their standing (see `merged`).
    pub merged_margin: f32,
    /// Where set, a merged hearing is recorded only where it hears the chords of the recent music change where
    /// the best parent does, and hears them alike to this degree: 1 the same roots, 2 also the same basses,
    /// 3 also the same triads, 4 the same chords in full, so that the two differ only in key or function.
    pub merged_kin: Option<u8>,
    /// Off at zero: a new reading also opens after the best hypothesis for each other way of hearing sevenths
    /// over the last `history_window` quarter notes, among those that hear the same triads, basses and keys
    /// as the best parent and differ from it only by hearing, as chord members, sevenths that have sounded,
    /// while its lead-in falls no more than this margin below the best parent's.
    /// Its new segment is held as `seventh_parent_kind` gives.
    pub seventh_parent_margin: f32,
    /// Where a segment opened after such a parent is held, as for `chord_parent_kind`.
    pub seventh_parent_kind: RivalKind,
    /// Also keeps, as seventh parents, hearings that leave out sevenths that the best parent hears as members,
    /// where the seventh has not sounded since the segment's first slice: 0 never, 1 held as
    /// `seventh_parent_kind` gives, 2 held beside the beam, at another level of detail. Round 50 (2): a
    /// sounded seventh heard as decoration keeps the hearing of the triad open, which the cost of notes
    /// struck together as a chord (`chord.ornamental_dissonance`) would otherwise close.
    pub seventh_parent_omits: u8,
    /// A round 35 probe, off by default: near-copies (see `near_copies`) over the last `history_window`
    /// quarter notes take one place in the beam, and one beside it: only the best of them is kept.
    pub near_copies: bool,
    /// A round 35 probe, off at zero: beyond the beam's width, the best hypothesis that reads each key
    /// not yet kept is also kept if its score falls no more than this margin below the best.
    pub plausible_key_margin: f32,
    /// As `plausible_key_margin`, for each chord with its bass not yet kept.
    pub plausible_chord_margin: f32,
    /// A round 12 probe, off by default: charges for a change of key that pruning leaves out for a while.
    pub deferred_charge: DeferredCharge,
    /// How many hypotheses are held at another level of detail than the beam's.
    pub detail: DetailConfig,
    /// For explaining a reading that pruning drops: keeps, beside the hypotheses kept otherwise, the best
    /// hypothesis that reads a slice with a label, at every slice from that one on. Off (`None`) in the bench.
    pub kept_reading: Option<KeptReading>,
    /// A trial, off (`None`) by default: keeps hypotheses by whether the notes fit their readings, merging those
    /// that hold the same reading, in place of the beam margin, the beam width, the limits on chord hypotheses and
    /// candidates, the best hypothesis of each key and the quota at the other level of detail (see `fit`).
    pub fit: Option<FitConfig>,
}

/// A slice and the label that `Config::kept_reading` keeps a hypothesis reading it with.
#[derive(Clone, Copy, Debug)]
pub struct KeptReading {
    pub slice: usize,
    pub label: crate::theory::label::Label,
}

/// The hypotheses held beside the beam at another level of detail:
/// those descending from a new segment opened after a rival of the `Detail` kind
/// (see `chord_hooks::RivalKind`), such as a brief chord that the beam hears as part of a longer one.
/// They never enter the beam, never lead a hypothesis of the beam, and take no part in the reading
/// at the moment, so the beam is the same with or without them.
/// Readings are offered from them beside the beam's. They take no part in the ranking at the end.
#[derive(Clone, Copy, Debug)]
pub struct DetailConfig {
    /// The most hypotheses held at another level of detail after each slice.
    /// Zero holds none, and a segment opened after a rival of the `Detail` kind then joins the beam.
    pub width: usize,
    /// The most chord hypotheses that they may read (zero: no limit).
    pub chord_width: usize,
}

impl DetailConfig {
    /// Holds no hypotheses at another level of detail.
    pub const OFF: DetailConfig = DetailConfig { width: 0, chord_width: 0 };
}

impl Config {
    /// Returns the most hypotheses of a layer that the beam may hold after each slice:
    /// for the top layer, the beam width. Zero sets no limit.
    pub fn width(&self, layer: Layer) -> usize {
        match layer {
            Layer::Chord => self.chord_hypothesis_width,
            Layer::Key => self.beam_width,
        }
    }
}

impl Default for Config {
    fn default() -> Config {
        Config {
            beam_width: 200,
            beam_margin: 3.5,
            each_key: true,
            hearings_per_key: 2,
            chord_hypothesis_width: 40,
            candidate_limit: 48,
            record_pruning: false,
            chord_parents: 1,
            chord_parent_kind: RivalKind::Detail,
            history_parents: 1,
            history_window: 8.0,
            history_function: true,
            history_parent_kind: RivalKind::Detail,
            history_parent_margin: 0.0,
            hearing_parent_margin: 0.25,
            merged_margin: 1.75,
            merged_kin: Some(4),
            seventh_parent_margin: 0.5,
            seventh_parent_kind: RivalKind::Reading,
            seventh_parent_omits: 2,
            near_copies: false,
            plausible_key_margin: 0.0,
            plausible_chord_margin: 0.0,
            deferred_charge: DeferredCharge::default(),
            kept_reading: None,
            detail: DetailConfig { width: 64, chord_width: 32 },
            fit: None,
        }
    }
}

pub struct Analysis {
    /// Every hypothesis that survived pruning,
    /// and every chord hypothesis that one of them interprets.
    /// The key layer's ranking at each slice is the beam after it.
    pub layers: Layers,
    /// The settled reading: the hypotheses left at the end, best first, each with its score once its last segment
    /// is closed. They are ranked after the whole piece has been heard, so only reports that may use
    /// hindsight read them; what is heard at a moment is read through `Heard`.
    pub settled: Vec<(KeyHypothesisId, f32)>,
    /// The hypotheses dropped at each slice, best first. Empty unless `Config::record_pruning` is set.
    pub pruned: Vec<Vec<Pruned>>,
    /// The new readings that the limit on candidates dropped at each slice.
    /// Empty unless `Config::record_pruning` is set.
    pub candidate_cuts: Vec<CandidateCut>,
    /// The time the search spent on each layer's work.
    pub timing: SearchTiming,
    /// What the trial basis of `Config::fit` did, when it is set.
    pub fit: Option<FitStats>,
}

impl Analysis {
    /// Returns the analysis as it stood once the search had read slice `last`: the beams, hypotheses, memories
    /// and merged hearings stored by then, and nothing stored after it. The settled ranking is kept only when
    /// `last` ends the piece, since it is ranked once the whole piece has been heard.
    pub fn heard_by(&self, last: usize) -> Analysis {
        let is_end = last + 1 == self.layers.pitch.len();
        Analysis {
            layers: self.layers.heard_by(last),
            settled: if is_end { self.settled.clone() } else { Vec::new() },
            pruned: self.pruned.iter().take(last + 1).cloned().collect(),
            candidate_cuts: self.candidate_cuts.iter().take(last + 1).cloned().collect(),
            timing: self.timing,
            fit: self.fit,
        }
    }
}

pub fn analyze(slices: &[Slice], rules: &RuleSet, config: &Config) -> Analysis {
    let Some(fit) = config.fit else { return analyze_once(slices, rules, config) };
    match analyze_by_fit(slices, rules, config, &fit) {
        Ok(analysis) => analysis,
        Err(stats) => {
            let by_score = Config { fit: None, ..config.clone() };
            Analysis { fit: Some(*stats), ..analyze_once(slices, rules, &by_score) }
        }
    }
}

/// Analyses with the trial basis of `Config::fit`, or returns what it did up to the slice where it reached the
/// safety stop.
fn analyze_by_fit(
    slices: &[Slice],
    rules: &RuleSet,
    config: &Config,
    fit: &FitConfig,
) -> Result<Analysis, Box<FitStats>> {
    let stretches = stretch_starts(slices);
    let mut search = Search { rules, config, stopwatch: Stopwatch::start(), stretches: &stretches };
    let mut layers = Layers::default();
    let (mut beam, mut detail): (Vec<KeyHypothesisId>, Vec<KeyHypothesisId>) = (Vec::new(), Vec::new());
    let pitch_params = rules.memory.of(&PITCH);
    let bass_params = rules.memory.of(&BASS_HELD);
    let mut stats = FitStats::default();
    for index in 0..slices.len() {
        layers.pitch.push(PitchMemory::after(layers.pitch.last(), slices, index, pitch_params));
        layers.bass.push(BassMemory::after(layers.bass.last(), slices, index, bass_params));
        let (pending, _) = search.step(&Moment { slices, index, layers: &layers }, &beam, &detail);
        let key_fits = KeyFits::of(&layers.pitch[index]);
        let keep = |hypotheses, must_keep, stats: &mut FitStats| {
            keep_fitting(&pending, hypotheses, slices, index, &key_fits, fit, must_keep, stats)
        };
        let kept = keep(&pending.key.hypotheses, true, &mut stats);
        let kept_detail = keep(&pending.detail.hypotheses, false, &mut stats);
        stats.census.add(&pending, &kept, &layers);
        let held = kept.len() + kept_detail.len();
        stats.most_held = stats.most_held.max(held as u64);
        if held > fit.safety_limit {
            stats.stop = Some((index, held));
            return Err(Box::new(stats));
        }
        (beam, detail) = commit(&mut layers, &pending.chord, kept, kept_detail);
        if config.merged_margin > 0.0 {
            let Layers { key, chord, merged, .. } = &mut layers;
            merged.record((key, chord), &pending.merged, (&beam, &detail), config.merged_margin);
        }
        layers.remember(slices);
        search.stopwatch.lap(SearchPart::Shared);
    }
    let ranking = rank_final(slices, &layers, &beam, rules);
    search.stopwatch.lap(SearchPart::Shared);
    let timing = search.stopwatch.timing();
    let (pruned, candidate_cuts) = (Vec::new(), Vec::new());
    Ok(Analysis { layers, settled: ranking, pruned, candidate_cuts, timing, fit: Some(stats) })
}

fn analyze_once(slices: &[Slice], rules: &RuleSet, config: &Config) -> Analysis {
    let stretches = stretch_starts(slices);
    let mut search = Search { rules, config, stopwatch: Stopwatch::start(), stretches: &stretches };
    let mut layers = Layers::default();
    let (mut beam, mut detail): (Vec<KeyHypothesisId>, Vec<KeyHypothesisId>) = (Vec::new(), Vec::new());
    let (mut pruned, mut candidate_cuts) = (Vec::new(), Vec::new());
    let pitch_params = rules.memory.of(&PITCH);
    let bass_params = rules.memory.of(&BASS_HELD);
    for index in 0..slices.len() {
        layers.pitch.push(PitchMemory::after(layers.pitch.last(), slices, index, pitch_params));
        layers.bass.push(BassMemory::after(layers.bass.last(), slices, index, bass_params));
        let (mut pending, cut) = search.step(&Moment { slices, index, layers: &layers }, &beam, &detail);
        if config.each_key && config.hearings_per_key > 1 {
            pending.remember_area_starts(&layers);
        }
        let moment = Moment { slices, index, layers: &layers };
        let deferred = if config.deferred_charge.horizon > 0.0 {
            deferred_charges(&pending, &moment, rules, config.deferred_charge)
        } else {
            Vec::new()
        };
        let recent = Recent {
            layers: &layers,
            slices,
            stretches: &stretches,
            at: index,
            window: config.history_window,
        };
        let (kept, dropped) = prune_deferring(&pending, config, &deferred, Some(&recent));
        let kept_detail = prune_detail(&pending, config, Some(&recent), &kept);
        (beam, detail) = commit(&mut layers, &pending.chord, kept, kept_detail);
        if config.merged_margin > 0.0 {
            let Layers { key, chord, merged, .. } = &mut layers;
            merged.record((key, chord), &pending.merged, (&beam, &detail), config.merged_margin);
        }
        layers.remember(slices);
        if config.record_pruning {
            pruned.push(dropped);
            candidate_cuts.push(cut.unwrap_or_default());
        }
        search.stopwatch.lap(SearchPart::Shared);
    }
    let ranking = rank_final(slices, &layers, &beam, rules);
    search.stopwatch.lap(SearchPart::Shared);
    Analysis {
        layers,
        settled: ranking,
        pruned,
        candidate_cuts,
        timing: search.stopwatch.timing(),
        fit: None,
    }
}

/// Ranks the hypotheses left at the end by their scores once their last segments are closed, best first.
fn rank_final(
    slices: &[Slice],
    layers: &Layers,
    beam: &[KeyHypothesisId],
    rules: &RuleSet,
) -> Vec<(KeyHypothesisId, f32)> {
    let end = slices.len();
    let finish = |hypothesis: KeyHypothesisId| {
        let (segment, key_hypothesis) = (layers.segment(hypothesis), layers.key.get(hypothesis));
        let chord_history = ChordHistory::new(layers, slices, key_hypothesis.reads);
        let chord = layers.chord.get(key_hypothesis.reads).score
            + chord_close(chord_history, &segment.heard, end, rules);
        let history = KeyHistory::new(layers, slices, hypothesis);
        let key = key_hypothesis.score + key_close(history, &segment, end, rules);
        (hypothesis, chord + key)
    };
    let mut ranking: Vec<(KeyHypothesisId, f32)> =
        beam.iter().map(|&hypothesis| finish(hypothesis)).collect();
    ranking.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranking
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
