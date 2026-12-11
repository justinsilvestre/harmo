//! Reads a Roman numeral label's figure in another key, as if the analysis had named that key instead.

use harmo::pitch::Tpc;
use harmo::theory::chord::Quality;
use harmo::theory::key::{Degree, Key, Mode};
use harmo::theory::label::Label;

/// Returns how far, in fifths, the chord's root moves when the label's figure is read in `target`.
///
/// - Augmented sixth chords keep their place relative to the tonic, since their figures name no degree.
/// - Applied chords move with the key they tonicize, whose degree is read in the target key.
/// - Other chords take the degree of their figure in the target key. In minor keys a figure on the
///   sixth or seventh degree is natural, except that diminished chords use the raised degree,
///   as in RomanText ("viio7" is built on the leading tone, "VII" on the subtonic).
pub fn root_motion(label: &Label, target: Key) -> Tpc {
    let transposition = target.tonic - label.key.tonic;
    if target.mode == label.key.mode || is_augmented_sixth(label.quality) {
        return transposition;
    }
    match (label.tonicized, label.secondary) {
        (Some(tonicized), Some(secondary)) => {
            let written = written_degree(label.key.mode, secondary);
            target.tpc_of(degree_in(target.mode, written, Quality::Major)) - tonicized.tonic
        }
        _ => {
            let written = written_degree(label.key.mode, label.degree);
            target.tpc_of(degree_in(target.mode, written, label.quality)) - label.root
        }
    }
}

fn is_augmented_sixth(quality: Quality) -> bool {
    matches!(quality, Quality::ItalianSixth | Quality::FrenchSixth | Quality::GermanSixth)
}

/// Returns the degree as a figure writes it, which in minor leaves the raised sixth and seventh unmarked.
fn written_degree(mode: Mode, degree: Degree) -> Degree {
    let is_raised_in_minor = mode == Mode::Minor && degree.alteration == 1 && degree.number >= 6;
    if is_raised_in_minor { Degree { alteration: 0, ..degree } } else { degree }
}

/// Returns the degree that a written figure stands for in a key of the given mode.
fn degree_in(mode: Mode, written: Degree, quality: Quality) -> Degree {
    let is_diminished =
        matches!(quality, Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh);
    let is_raised = mode == Mode::Minor && is_diminished && written.alteration == 0 && written.number >= 6;
    if is_raised { Degree { alteration: 1, ..written } } else { written }
}
