//! A trial basis for what the search keeps (off by default): interpretations are kept while the notes fit
//! their latest reading, and those that arrive at the same reading are merged, keeping the one whose past
//! scores best, as in Temperley's method (2001, pp. 15–19). There is no margin below the best hypothesis and
//! no limit on how many hypotheses, chords or keys are held. A limit on the hypotheses held remains only as a
//! safety stop for running time: where it is reached, the piece is analysed again with the pruning by score,
//! and the stop is reported.
//!
//! The notes fit a reading where both hold:
//! - **its chord:** no note sounding in its segment contradicts the chord (`chord_fit::contradicts`): every
//!   note outside it is heard as decoration. Notes are judged as they are struck, and every note sounding at
//!   the segment's first slice is judged there.
//! - **its key:** the music heard so far, as the pitch memory holds it, fits the key's profile within
//!   `FitConfig::key_margin` per quarter note of the key it fits best, as `key.context_profile` weighs it.

use super::chord_hooks::ChordSliceContext;
use super::pending::{Pending, PendingKeyHypothesis};
use crate::memory::pitch::PitchMemory;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord_fit::contradiction;
use crate::rules::key_profile::{natural_minor_logs, profile_logs};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::{Key, Mode};
use serde::Serialize;
use std::collections::HashMap;

/// The settings of the trial basis.
#[derive(Clone, Copy, Debug)]
pub struct FitConfig {
    /// How far, per quarter note, the music heard so far may fit a key's profile less well than the key it fits
    /// best. Infinite: no test of the key.
    pub key_margin: f32,
    /// Which notes outside a reading's chord drop it (see `chord_fit::contradiction`): 0 none; 1 a bass struck on
    /// a strong beat and an accented note struck into a whole chord of its own; 2 also a note neither approached
    /// nor left by step; 3 also one approached by step or resolved by step later within the look-ahead.
    pub chord_test: u8,
    /// Whether hypotheses holding the same reading are merged only where their latest segments began at the
    /// same slice; otherwise wherever they began.
    pub merge_by_start: bool,
    /// The most hypotheses held after a slice, in the beam and beside it, before the safety stop.
    pub safety_limit: usize,
}

impl Default for FitConfig {
    fn default() -> FitConfig {
        FitConfig { key_margin: f32::INFINITY, chord_test: 3, merge_by_start: false, safety_limit: 20_000 }
    }
}

/// How far each key's profile fit to the music heard so far falls below the best key's, per quarter note.
pub struct KeyFits {
    /// By mode (major, minor), then tonic pitch class.
    shortfalls: [[f32; 12]; 2],
}

impl KeyFits {
    pub fn of(memory: &PitchMemory) -> KeyFits {
        let weights = &memory.weights;
        let total: f32 = weights.iter().sum();
        if total <= 0.0 {
            return KeyFits { shortfalls: [[0.0; 12]; 2] };
        }
        let fit = |logs: &[f32; 12], tonic: usize| -> f32 {
            (0..12).map(|pc| weights[pc] * logs[(pc + 12 - tonic) % 12]).sum::<f32>() / total
        };
        let mut fits = [[0.0f32; 12]; 2];
        for tonic in 0..12 {
            fits[0][tonic] = fit(profile_logs(Mode::Major), tonic);
            fits[1][tonic] = fit(profile_logs(Mode::Minor), tonic).max(fit(natural_minor_logs(), tonic));
        }
        let best = fits.iter().flatten().copied().fold(f32::NEG_INFINITY, f32::max);
        KeyFits { shortfalls: fits.map(|mode| mode.map(|f| best - f)) }
    }

    pub fn shortfall(&self, key: Key) -> f32 {
        let mode = if key.mode == Mode::Major { 0 } else { 1 };
        self.shortfalls[mode][pitch_class(key.tonic) as usize]
    }
}

/// Reports whether no note of slice `index` that is judged there contradicts the chord: every sounding note
/// where the slice opens the segment, and otherwise the notes struck at it.
pub fn chord_fits(slices: &[Slice], index: usize, chord: Chord, is_opening: bool, test: u8) -> bool {
    let context = ChordSliceContext::at(slices, index, chord, is_opening);
    let level = |reason: &str| match reason {
        "strong_bass" | "struck_chord" => 1,
        "unresolved" => 2,
        _ => 3,
    };
    let contradicts = |note| contradiction(&context, note).is_some_and(|reason| level(reason) <= test);
    !context.slice.notes.iter().any(|note| (is_opening || note.attacked) && contradicts(note))
}

/// What the trial basis did over a piece.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq)]
pub struct FitStats {
    /// Hypotheses dropped because a note contradicted their chord, or the music heard fell beyond their key.
    pub chord_drops: u64,
    pub key_drops: u64,
    /// Hypotheses merged into a better one holding the same reading.
    pub merged: u64,
    /// Slices where no hypothesis fitted, so that the best one was kept.
    pub unfitted_slices: u64,
    /// The most hypotheses held after a slice.
    pub most_held: u64,
    /// Where the safety stop was reached: the slice and the hypotheses held there.
    pub stop: Option<(usize, usize)>,
    /// What the beam held, summed over slices.
    pub census: super::fit_census::Census,
}

/// Keeps the pending hypotheses of one level whose readings the notes fit, merging those that hold the same
/// reading, best first by score. Where none fits and `must_keep` is set, keeps the best one.
#[allow(clippy::too_many_arguments)]
pub fn keep_fitting(
    pending: &Pending,
    hypotheses: &[PendingKeyHypothesis],
    slices: &[Slice],
    index: usize,
    key_fits: &KeyFits,
    config: &FitConfig,
    must_keep: bool,
    stats: &mut FitStats,
) -> Vec<PendingKeyHypothesis> {
    let mut chord_fit: HashMap<(Chord, bool), bool> = HashMap::new();
    let mut ranked: Vec<(f32, PendingKeyHypothesis)> =
        hypotheses.iter().map(|h| (pending.score(h), *h)).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut seen: HashMap<(Chord, Tpc, super::model::Function, u32), ()> = HashMap::new();
    let mut kept = Vec::new();
    for &(_, hypothesis) in &ranked {
        let segment = pending.segment(&hypothesis);
        let is_opening = segment.heard.start as usize == index;
        let chord = segment.heard.chord;
        if config.chord_test > 0
            && !*chord_fit
                .entry((chord, is_opening))
                .or_insert_with(|| chord_fits(slices, index, chord, is_opening, config.chord_test))
        {
            stats.chord_drops += 1;
            continue;
        }
        if key_fits.shortfall(segment.function.key) > config.key_margin {
            stats.key_drops += 1;
            continue;
        }
        let start = if config.merge_by_start { segment.heard.start } else { 0 };
        let state = (chord, segment.heard.bass_tpc(), segment.function, start);
        if seen.insert(state, ()).is_some() {
            stats.merged += 1;
            continue;
        }
        kept.push(hypothesis);
    }
    if kept.is_empty()
        && must_keep
        && let Some(&(_, best)) = ranked.first()
    {
        stats.unfitted_slices += 1;
        kept.push(best);
    }
    kept
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;
