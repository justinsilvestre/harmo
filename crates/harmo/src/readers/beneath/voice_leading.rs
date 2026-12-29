//! What the rules ask of two chords: whether they are forms of one chord, and how the bass goes from one to the other.

use super::How;
use crate::pitch::pitch_class;
use crate::theory::chord::Quality;
use crate::theory::label::Label;

/// Whether two readings name one chord, over whatever bass and with or without a seventh. The dominant and the leading-tone
/// chord count as one: both lead to the tonic.
pub fn is_same_chord(a: &Label, b: &Label) -> bool {
    a.key == b.key && (is_same_root(a, b) || (is_dominant(a) && is_dominant(b)))
}

pub fn is_same_root(a: &Label, b: &Label) -> bool {
    (a.root, a.tonicized) == (b.root, b.tonicized)
}

pub fn is_tonic(label: &Label) -> bool {
    label.tonicized.is_none() && label.root == label.key.tonic
}

/// The tonic triad over its fifth, which in most places delays a dominant.
pub fn is_tonic_six_four(label: &Label) -> bool {
    is_tonic(label) && label.inversion == 2 && matches!(label.quality, Quality::Major | Quality::Minor)
}

pub fn is_dominant(label: &Label) -> bool {
    let is_fifth = label.root == label.key.tonic + 1;
    let is_leading_tone = label.root == label.key.tonic + 5;
    label.tonicized.is_none()
        && ((is_fifth && matches!(label.quality, Quality::Major | Quality::DominantSeventh))
            || (is_leading_tone && is_diminished(label.quality)))
}

fn is_diminished(quality: Quality) -> bool {
    matches!(quality, Quality::Diminished | Quality::HalfDiminishedSeventh | Quality::DiminishedSeventh)
}

/// Whether a dominant can't stand without the tonic it leads to: the leading-tone chord, or a dominant seventh whose root
/// is not in the bass.
pub fn needs_its_tonic(label: &Label) -> bool {
    is_dominant(label)
        && (is_diminished(label.quality)
            || (label.quality == Quality::DominantSeventh && label.inversion > 0))
}

/// Whether a chord goes where such a chord usually goes: an applied chord to the chord it is applied to, or to another
/// chord applied to the same; an augmented sixth to the dominant. A six-four that delays the dominant counts as one.
pub fn goes_to_its_goal(chord: &Label, next: &Label) -> bool {
    let reaches_dominant = is_dominant(next) || is_tonic_six_four(next);
    let is_augmented_sixth =
        matches!(chord.quality, Quality::ItalianSixth | Quality::FrenchSixth | Quality::GermanSixth);
    match chord.tonicized {
        _ if is_augmented_sixth => reaches_dominant,
        Some(goal) => {
            goal.tonic == next.root
                || next.tonicized == Some(goal)
                || (goal.tonic == chord.key.tonic + 1 && reaches_dominant)
        }
        None => false,
    }
}

/// Whether the root of a chord falls a fifth to the next one's, as a predominant's does to the dominant and a dominant's to
/// the tonic.
pub fn falls_a_fifth(chord: &Label, next: &Label) -> bool {
    rise(next.root, chord.root) == 7
}

pub fn is_same_bass(a: &Label, b: &Label) -> bool {
    rise(a.bass(), b.bass()) == 0
}

/// Whether the bass stays or moves by a step from one chord to the next.
pub fn moves_by_step(a: &Label, b: &Label) -> bool {
    matches!(rise(a.bass(), b.bass()), 0 | 1 | 2 | 10 | 11)
}

/// Names what the bass does from the main chord to the chord or chords between, and on to the main chord again.
pub fn how_the_bass_goes((from, first): (&Label, &Label), (last, to): (&Label, &Label)) -> How {
    let (into, out) = (rise(from.bass(), first.bass()), rise(last.bass(), to.bass()));
    match (moves_by_step(from, first), moves_by_step(last, to)) {
        (true, true) if into == 0 && out == 0 => How::OverHeldBass,
        (true, true) if from.bass() == to.bass() => How::Neighbor,
        (true, true) => How::Passing,
        _ => How::IncompleteNeighbor,
    }
}

/// The semitones from one pitch up to another, within the octave.
fn rise(from: i32, to: i32) -> u8 {
    (12 + pitch_class(to) - pitch_class(from)) % 12
}
