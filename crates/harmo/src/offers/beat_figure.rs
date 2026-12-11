//! The figure of a harmony heard in a span of music: the chord member in the bass, and whether the seventh
//! sounds, keeping the harmony's key, root and triad.

use crate::pitch::{Tpc, pitch_class};
use crate::score::model::Offset;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;

/// How far past the onset the figure may look, in quarter notes.
const LOOKAHEAD: Offset = 2.0;
const EPSILON: f64 = 1e-6;

/// Returns the triad a seventh chord is built on, or the quality itself.
pub fn triad_of(quality: Quality) -> Quality {
    quality.triad().unwrap_or(quality)
}

/// Returns the figure of a harmony heard between two times, looking at most two quarter notes past the onset,
/// with a seventh if one sounds then: the lowest chord tone sounding at the onset, or else the first struck
/// before the end, and the label's own bass if none sounds.
pub fn figure_between(slices: &[Slice], label: Label, (onset, end): (Offset, Offset)) -> Label {
    let horizon = end.min(onset + LOOKAHEAD);
    let sounding = || {
        let first = slices.partition_point(|s| s.start <= onset + EPSILON).saturating_sub(1);
        slices[first..].iter().take_while(move |s| s.start < horizon - EPSILON)
    };
    let sounds = |quality: &Quality| {
        let seventh = pitch_class(label.root + quality.template()[3]);
        sounding().any(|slice| slice.notes.iter().any(|n| pitch_class_of(n.midi) == seventh))
    };
    let quality =
        seventh_candidates(label.quality).into_iter().find(sounds).unwrap_or(triad_of(label.quality));
    let chord = Chord::new(label.root, quality);
    let member = |midi: i32| chord.members().find(|&m| pitch_class(m) == pitch_class_of(midi));
    let lowest = |slice: &Slice| slice.notes.iter().find_map(|n| member(n.midi));
    let bass: Tpc = sounding().find_map(lowest).unwrap_or(label.bass());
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
