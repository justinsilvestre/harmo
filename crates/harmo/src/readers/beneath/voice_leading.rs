//! What the rules ask of two chords: whether they are forms of one chord, and how the bass goes from one to the other.

use super::How;
use crate::pitch::pitch_class;
use crate::theory::chord::Quality;
use crate::theory::key::Mode;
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

/// Whether a chord is the dominant or the leading-tone chord of another: of the tonic, of the chord it is applied to, or,
/// as the chord on the lowered seventh degree in minor, of the third.
pub fn is_dominant_of(chord: &Label, goal: &Label) -> bool {
    let (tonic, major) =
        (chord.key.tonic, matches!(chord.quality, Quality::Major | Quality::DominantSeventh));
    let leads_to = match chord.tonicized {
        Some(applied_to) => Some(applied_to.tonic),
        None if is_dominant(chord) => Some(tonic),
        None if chord.key.mode == Mode::Minor && major && chord.root == tonic - 2 => Some(tonic - 3),
        None => None,
    };
    leads_to == Some(goal.root)
}

/// Whether a dominant takes the music to its goal by itself: over its root, and not on the leading tone.
pub fn is_strong_dominant(label: &Label) -> bool {
    label.inversion == 0 && matches!(label.quality, Quality::Major | Quality::DominantSeventh)
}

/// Whether a chord stands where the dominant before it leads: its goal, or in place of the tonic the triad on the sixth
/// degree, or the tonic after an applied chord.
pub fn resolves(chord: &Label, before: &Label) -> bool {
    let is_sixth = chord.root == chord.key.tonic + if chord.key.mode == Mode::Major { 3 } else { -4 };
    let is_deceptive = is_dominant(before) && chord.key == before.key && is_sixth && chord.inversion == 0;
    let is_led_to = is_dominant(before) || before.tonicized.is_some();
    is_dominant_of(before, chord) || (is_led_to && is_tonic(chord)) || is_deceptive
}

/// Whether the triad of a chord belongs whole to another, as where one chord is named in two keys, or where its seventh or
/// the raised note of an augmented sixth comes and goes.
pub fn is_part_of(chord: &Label, main: &Label) -> bool {
    let members: Vec<_> = main.chord().members().collect();
    chord.chord().members().take(3).all(|member| members.contains(&member))
}

/// Whether a chord is too unstable to be the one that goes on: a tonic six-four, which mostly stands for the dominant it
/// delays, or a seventh chord over its own seventh, but for the dominant's.
pub fn is_unstable(label: &Label) -> bool {
    is_tonic_six_four(label) || (label.inversion == 3 && !is_dominant(label) && label.tonicized.is_none())
}

/// Whether a chord prepares the dominant that it goes to, or the six-four that delays it: one on the fourth degree or the
/// lowered second, or one on the second whose root falls a fifth.
pub fn prepares_dominant(chord: &Label, next: &Label) -> bool {
    let degree = chord.root - chord.key.tonic;
    let is_ready = matches!(degree, -1 | -5) || (degree == 2 && falls_a_fifth(chord, next));
    is_ready && chord.tonicized.is_none() && (is_dominant(next) || is_tonic_six_four(next))
}

/// Whether a chord goes where such a chord usually goes: an applied chord to the chord it is applied to, or to another
/// chord applied to the same; an augmented sixth to the dominant. A six-four that delays the dominant counts as one.
pub fn goes_to_its_goal(chord: &Label, next: &Label) -> bool {
    let reaches_dominant = is_dominant(next) || is_tonic_six_four(next);
    match chord.tonicized {
        _ if is_augmented_sixth(chord) => reaches_dominant,
        Some(goal) => {
            goal.tonic == next.root
                || next.tonicized == Some(goal)
                || (goal.tonic == chord.key.tonic + 1 && reaches_dominant)
        }
        None => false,
    }
}

pub fn is_augmented_sixth(label: &Label) -> bool {
    matches!(label.quality, Quality::ItalianSixth | Quality::FrenchSixth | Quality::GermanSixth)
}

pub fn is_applied_to(label: &Label, root: i32) -> bool {
    label.tonicized.is_some_and(|goal| goal.tonic == root)
}

/// Whether a chord is one of the two that most often prepare the dominant, on the second and on the fourth degree.
pub fn is_predominant(label: &Label) -> bool {
    label.tonicized.is_none() && matches!(label.root - label.key.tonic, -1 | 2)
}

/// Whether the root of a chord falls a fifth to the next one's, as a predominant's does to the dominant and a dominant's to
/// the tonic. A tonic six-four counts as the dominant on its bass, which it delays.
pub fn falls_a_fifth(chord: &Label, next: &Label) -> bool {
    let reached = if is_tonic_six_four(next) { next.bass() } else { next.root };
    rise(reached, chord.root) == 7
}

pub fn is_same_bass(a: &Label, b: &Label) -> bool {
    rise(a.bass(), b.bass()) == 0
}

/// Whether the bass stays or moves by a step from one chord to the next.
pub fn moves_by_step(a: &Label, b: &Label) -> bool {
    matches!(rise(a.bass(), b.bass()), 0 | 1 | 2 | 10 | 11)
}

/// Whether the bass moves by step through all the chords, and always up or always down.
pub fn goes_one_way(labels: &[&Label]) -> bool {
    let rises: Vec<u8> = labels.windows(2).map(|pair| rise(pair[0].bass(), pair[1].bass())).collect();
    rises.iter().all(|rise| matches!(rise, 1 | 2)) || rises.iter().all(|rise| matches!(rise, 10 | 11))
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
