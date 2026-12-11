//! Finds runs of labels whose chords belong to the other mode than the key the analysis names.
//!
//! A chord fits a mode when all its tones lie in that mode's scale:
//! the major scale, or natural minor with the leading tone added.
//! Chords that fit both modes, such as V and viio, and chromatic chords, such as applied chords
//! and augmented sixths, say nothing about the mode.
//! A few borrowed chords inside a key are ordinary mixture, so a run is reported only when no chord
//! of the named mode interrupts it and it includes the other mode's tonic triad and another of its chords,
//! as when an analysis keeps "g:" over I, IV and vi after G major has returned.
//! Moving such a run to the parallel key leaves every chord, and so its fit, unchanged.

use super::piece::{LabelSpan, PieceFit};
use harmo::theory::key::Mode;
use serde::Serialize;

/// The fewest labels of the other mode for a run to be reported.
const MINIMUM_OTHER_MODE_LABELS: usize = 3;
/// The fewest distinct roots among them: a major tonic alone, as at the end of a piece in minor,
/// does not make a passage in the other mode.
const MINIMUM_OTHER_MODE_ROOTS: usize = 2;

/// Tones of each mode's scale, in fifths above the tonic.
const MAJOR_SCALE: [i32; 7] = [-1, 0, 1, 2, 3, 4, 5];
/// Natural minor plus the leading tone, which minor keys' V and viio use.
const MINOR_SCALE: [i32; 8] = [-4, -3, -2, -1, 0, 1, 2, 5];
/// The third above the tonic in each mode, in fifths.
const MAJOR_THIRD: i32 = 4;
const MINOR_THIRD: i32 = -3;

/// Which modes of the label's key a chord belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ModeFit {
    /// Only the mode the analysis names.
    Named,
    /// Only the parallel mode.
    Other,
    /// Both modes, or neither.
    Neutral,
}

#[derive(Clone, Debug, Serialize)]
pub struct ModeRun {
    pub piece: String,
    pub analyst: String,
    /// The key the labels name, such as "g", and its parallel, such as "G".
    pub key: String,
    pub parallel: String,
    pub first_measure: String,
    pub last_measure: String,
    pub labels: usize,
    pub other_mode_labels: usize,
    /// The distinct figures of the other mode's chords, in order of first appearance.
    pub figures: Vec<String>,
    pub frames: f64,
}

/// Returns the runs of at least `minimum_frames` frames whose labels use only chords of the other mode,
/// or chords shared by both, and include the other mode's tonic triad and another of its chords.
pub fn find_mode_runs(piece: &PieceFit, minimum_frames: f64) -> Vec<ModeRun> {
    let fits: Vec<ModeFit> = piece.spans.iter().map(mode_fit).collect();
    let mut runs = Vec::new();
    let mut first = 0;
    for index in 1..=piece.spans.len() {
        let breaks = index == piece.spans.len()
            || fits[index] == ModeFit::Named
            || piece.spans[index].label.key != piece.spans[first].label.key;
        if breaks {
            runs.extend(describe_run(piece, &fits, (first, index)));
            first = if index < fits.len() && fits[index] == ModeFit::Named { index + 1 } else { index };
        }
    }
    runs.retain(|r: &ModeRun| r.frames >= minimum_frames);
    runs
}

/// Describes the labels from `start` up to `end`, trimmed to the first and last of the other mode,
/// if they make a run.
fn describe_run(piece: &PieceFit, fits: &[ModeFit], (start, end): (usize, usize)) -> Option<ModeRun> {
    let others: Vec<usize> = (start..end.min(fits.len())).filter(|i| fits[*i] == ModeFit::Other).collect();
    let (&first, &last) = (others.first()?, others.last()?);
    let spans = &piece.spans[first..=last];
    let mut roots: Vec<_> = others.iter().map(|i| piece.spans[*i].label.root).collect();
    roots.sort();
    roots.dedup();
    let is_run = others.len() >= MINIMUM_OTHER_MODE_LABELS
        && roots.len() >= MINIMUM_OTHER_MODE_ROOTS
        && spans.iter().any(is_other_tonic);
    if !is_run {
        return None;
    }
    let mut figures: Vec<String> = Vec::new();
    for index in &others {
        let figure = piece.spans[*index].label.figure();
        if !figures.contains(&figure) {
            figures.push(figure);
        }
    }
    let key = spans[0].label.key;
    let parallel = harmo::theory::key::Key::new(key.tonic, other(key.mode));
    Some(ModeRun {
        piece: piece.id.clone(),
        analyst: piece.analyst.clone(),
        key: key.name(),
        parallel: parallel.name(),
        first_measure: spans[0].measure_name(),
        last_measure: spans[spans.len() - 1].measure_name(),
        labels: spans.len(),
        other_mode_labels: others.len(),
        figures,
        frames: spans.iter().map(LabelSpan::frames).sum(),
    })
}

fn mode_fit(span: &LabelSpan) -> ModeFit {
    let intervals = || span.pitches.iter().map(|p| p - span.label.key.tonic);
    let in_major = intervals().all(|i| MAJOR_SCALE.contains(&i));
    let in_minor = intervals().all(|i| MINOR_SCALE.contains(&i));
    let named = span.label.key.mode;
    match (in_major, in_minor) {
        (true, false) if named == Mode::Major => ModeFit::Named,
        (true, false) => ModeFit::Other,
        (false, true) if named == Mode::Minor => ModeFit::Named,
        (false, true) => ModeFit::Other,
        _ => ModeFit::Neutral,
    }
}

/// Reports whether the label is the tonic triad or seventh chord of the parallel key.
fn is_other_tonic(span: &LabelSpan) -> bool {
    let key = span.label.key;
    let third = if key.mode == Mode::Major { MINOR_THIRD } else { MAJOR_THIRD };
    span.label.tonicized.is_none()
        && span.label.root == key.tonic
        && span.pitches.contains(&(key.tonic + third))
}

fn other(mode: Mode) -> Mode {
    match mode {
        Mode::Major => Mode::Minor,
        Mode::Minor => Mode::Major,
    }
}
