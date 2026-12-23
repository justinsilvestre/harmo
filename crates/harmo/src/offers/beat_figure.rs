//! The figure of a harmony heard in a stretch of music: the chord member in the bass, and whether the seventh
//! sounds, keeping the harmony's key, root and triad.

use crate::pitch::{Tpc, pitch_class};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;

/// Returns the triad a seventh chord is built on, or the quality itself.
pub fn triad_of(quality: Quality) -> Quality {
    quality.triad().unwrap_or(quality)
}

/// Returns the figure of a harmony heard over `slices`, with a seventh if one sounds there: its bass is the lowest
/// chord tone of the first slice that has one, or the label's own bass if none sounds.
pub fn figure_over(slices: &[Slice], label: Label) -> Label {
    let sounds = |quality: &Quality| {
        let seventh = pitch_class(label.root + quality.template()[3]);
        slices.iter().any(|slice| slice.notes.iter().any(|n| pitch_class_of(n.midi) == seventh))
    };
    let quality =
        seventh_candidates(label.quality).into_iter().find(sounds).unwrap_or(triad_of(label.quality));
    let chord = Chord::new(label.root, quality);
    let member = |midi: i32| chord.members().find(|&m| pitch_class(m) == pitch_class_of(midi));
    let lowest = |slice: &Slice| slice.notes.iter().find_map(|n| member(n.midi));
    let bass: Tpc = slices.iter().find_map(lowest).unwrap_or(label.bass());
    Label::new(label.key, label.tonicized, chord, bass)
}

/// Returns the seventh chords whose seventh may be heard over a harmony, the label's own first.
fn seventh_candidates(quality: Quality) -> Vec<Quality> {
    let own = quality.triad().map(|_| quality);
    let common = match triad_of(quality) {
        Quality::Major => vec![Quality::DominantSeventh, Quality::MajorSeventh],
        Quality::Minor => vec![Quality::MinorSeventh],
        Quality::Diminished => vec![Quality::HalfDiminishedSeventh, Quality::DiminishedSeventh],
        _ => vec![],
    };
    own.into_iter().chain(common.into_iter().filter(|&q| Some(q) != own)).collect()
}

fn pitch_class_of(midi: i32) -> u8 {
    midi.rem_euclid(12) as u8
}
