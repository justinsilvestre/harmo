//! Classifies a span of music by whether the notes sounding in it spell the expert's chord.
//!
//! The classification is for reports only: it splits the music so that accuracy can be read
//! separately where the notes favour the expert's root and where they do not.
//! No rule of the engine uses it, though the offers use the measure of fit it builds on.

pub use harmo::theory::pitch_class_fit::{PcSet, PcWeights, fit, transpose};
use harmo::theory::pitch_class_fit::{TEMPLATES, members};

/// The share of the sounding duration above which tones outside the expert's chord make it "foreign".
pub const FOREIGN_SHARE: f64 = 0.25;

/// Whether the notes of a span spell the expert's chord.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SurfaceClass {
    /// No note sounds in the span.
    Silent,
    /// The expert's chord fits the notes strictly better than every chord on another root.
    Clear,
    /// A chord on another root fits the notes as well as the expert's or better.
    Hard(HardShape),
}

/// Why the notes of a hard span do not spell the expert's chord, checked in this order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HardShape {
    /// Fewer than three of the expert chord's tones sound.
    Thin,
    /// Tones outside the expert's chord take more than `FOREIGN_SHARE` of the sounding duration.
    Foreign,
    /// The best-fitting chord on another root lies a third (3 or 4 semitones) above or below.
    Third,
    Other,
}

/// Classifies a span, given the expert chord's root and pitch classes and the sounding weights.
pub fn classify(root: u8, chord: PcSet, weights: &PcWeights) -> SurfaceClass {
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        return SurfaceClass::Silent;
    }
    let (rival_root, rival_fit) = best_rival(root, weights);
    if fit(chord, weights) > rival_fit + 1e-9 {
        return SurfaceClass::Clear;
    }
    let sounding_tones = members(chord).filter(|&pc| weights[pc] > 0.0).count();
    let inside: f64 = members(chord).map(|pc| weights[pc]).sum();
    let shape = if sounding_tones < 3 {
        HardShape::Thin
    } else if total - inside > FOREIGN_SHARE * total {
        HardShape::Foreign
    } else if matches!((rival_root + 12 - root) % 12, 3 | 4 | 8 | 9) {
        HardShape::Third
    } else {
        HardShape::Other
    };
    SurfaceClass::Hard(shape)
}

/// Returns the root and fit of the best-fitting candidate chord on a root other than `root`,
/// taking the first in order of root and template on a tie.
pub fn best_rival(root: u8, weights: &PcWeights) -> (u8, f64) {
    let mut best = (root, f64::NEG_INFINITY);
    for candidate in (0..12u8).filter(|&r| r != root) {
        for template in TEMPLATES {
            let fitted = fit(transpose(template, candidate), weights);
            if fitted > best.1 {
                best = (candidate, fitted);
            }
        }
    }
    best
}
