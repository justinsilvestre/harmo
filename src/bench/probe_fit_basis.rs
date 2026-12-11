//! A probe for the trial basis of keeping hypotheses by fit (`engine::fit`): at each frame that the main expert
//! labels, whether the notes contradict the expert's chord, as the trial's chord test judges them, and why, and
//! how far the music heard so far fits the expert's key below the key it fits best, per quarter note.

use super::frames::frame_slices;
use super::runner::BenchPiece;
use crate::engine::chord_hooks::ChordSliceContext;
use crate::engine::fit::KeyFits;
use crate::engine::ruleset::RuleSet;
use crate::memory::pitch::{PITCH, PitchMemory};
use crate::rules::chord_fit::contradiction;
use crate::theory::label::Label;
use rayon::prelude::*;
use std::collections::BTreeMap;

/// The tallies of one or more pieces.
#[derive(Default)]
pub struct FitBasis {
    pub frames: u64,
    /// Frames whose main expert's chord a note contradicts, and those where every expert's is.
    pub contradicted: u64,
    pub all_contradicted: u64,
    /// Contradicted frames by the reason of the first contradicting note, and whether it is the melody's.
    pub reasons: BTreeMap<String, u64>,
    /// The main expert key's shortfall at each frame, and the least of the experts' keys'.
    pub shortfalls: Vec<f32>,
    pub best_shortfalls: Vec<f32>,
}

pub fn probe(pieces: &[BenchPiece], rules: &RuleSet) -> FitBasis {
    let parts: Vec<FitBasis> = pieces.par_iter().map(|piece| piece_basis(piece, rules)).collect();
    let mut sum = FitBasis::default();
    for part in parts {
        sum.frames += part.frames;
        sum.contradicted += part.contradicted;
        sum.all_contradicted += part.all_contradicted;
        for (reason, n) in part.reasons {
            *sum.reasons.entry(reason).or_default() += n;
        }
        sum.shortfalls.extend(part.shortfalls);
        sum.best_shortfalls.extend(part.best_shortfalls);
    }
    sum
}

/// Returns why a note contradicts the label's chord at `frame`, if one does, with whether it is the melody's;
/// `None` where the analysis does not label the frame.
fn judged(
    piece: &BenchPiece,
    labels: &[Option<Label>],
    at: &[usize],
    frame: usize,
) -> Option<Option<(&'static str, bool)>> {
    let label = labels.get(frame).copied().flatten()?;
    let mut first = frame;
    while first > 0 && labels[first - 1] == Some(label) {
        first -= 1;
    }
    let (slice, opening) = (at[frame], at[first]);
    let context = ChordSliceContext::at(&piece.slices, slice, label.chord(), slice == opening);
    let found = context.slice.notes.iter().find_map(|note| {
        let is_judged = slice == opening || note.attacked;
        if !is_judged {
            return None;
        }
        contradiction(&context, note).map(|reason| (reason, note.melody))
    });
    Some(found)
}

fn piece_basis(piece: &BenchPiece, rules: &RuleSet) -> FitBasis {
    let slices = &piece.slices;
    let params = rules.memory.of(&PITCH);
    let mut memories: Vec<PitchMemory> = Vec::with_capacity(slices.len());
    for index in 0..slices.len() {
        let memory = PitchMemory::after(memories.last(), slices, index, params);
        memories.push(memory);
    }
    let analyses: Vec<&[Option<Label>]> =
        piece.analyses.iter().map(|(_, labels)| labels.as_slice()).collect();
    let count = analyses[0].len();
    let at = frame_slices(slices, count);
    let mut basis = FitBasis::default();
    for frame in 0..count {
        let Some(main) = analyses[0][frame] else { continue };
        basis.frames += 1;
        let verdicts: Vec<Option<(&'static str, bool)>> =
            analyses.iter().filter_map(|labels| judged(piece, labels, &at, frame)).collect();
        if let Some(Some((reason, melody))) = verdicts.first() {
            basis.contradicted += 1;
            let name = format!("{reason}{}", if *melody { " (melody)" } else { "" });
            *basis.reasons.entry(name).or_default() += 1;
        }
        if verdicts.iter().all(Option::is_some) {
            basis.all_contradicted += 1;
        }
        let fits = KeyFits::of(&memories[at[frame]]);
        basis.shortfalls.push(fits.shortfall(main.key));
        let least = analyses
            .iter()
            .filter_map(|labels| labels.get(frame).copied().flatten())
            .map(|label| fits.shortfall(label.key))
            .fold(f32::INFINITY, f32::min);
        basis.best_shortfalls.push(least);
    }
    basis
}

/// Prints the tallies and the quantiles of the key shortfalls.
pub fn print(basis: &mut FitBasis) {
    let share = |n: u64| 100.0 * n as f64 / basis.frames.max(1) as f64;
    println!("labelled frames: {}", basis.frames);
    println!(
        "main expert's chord contradicted: {:.2}%; every expert's: {:.2}%",
        share(basis.contradicted),
        share(basis.all_contradicted)
    );
    for (reason, n) in &basis.reasons {
        println!("  {reason}: {:.2}%", share(*n));
    }
    let FitBasis { shortfalls, best_shortfalls, .. } = basis;
    for (name, values) in [("main expert's key", shortfalls), ("best expert's key", best_shortfalls)] {
        values.sort_by(f32::total_cmp);
        let quantile =
            |q: f64| values.get(((values.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0.0);
        let qs = [0.5, 0.9, 0.95, 0.98, 0.99, 0.995, 0.999];
        let text: Vec<String> = qs.iter().map(|&q| format!("{}% {:.3}", q * 100.0, quantile(q))).collect();
        println!("{name} shortfall per quarter note: {}", text.join(", "));
    }
}
