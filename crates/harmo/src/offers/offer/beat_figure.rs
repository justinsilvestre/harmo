//! Offers the first reading's harmony as heard at the beat: in the same key, with the chord member sounding
//! lowest at the beat's onset as its bass, and with or without the seventh as the beat sounds it. A segment's bass
//! is decided over the whole segment, so a chord whose bass moves, or that a lower chord tone undercuts later, is
//! offered in one inversion only; the figure at the beat is the inversion heard there (Kostka, Payne and Almén
//! 2023, p. 115). Beside a first reading offered alone the figure is offered as the beat sounds it; beside other
//! readings, only where its bass is struck at the beat as the lowest note. A triad's six-four, where the first
//! reading is not one, is offered only where its bass is struck at the beat under another pitch class, and then
//! beside a first reading alone as well, after the readings offered before the figure struck at the beat.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::added::figure::beat_figure;
use crate::offers::beat_figure::triad_of;
use crate::pitch::pitch_class;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;

/// The metric level from which a slice's onset counts as a beat.
const BEAT_LEVEL: u8 = 2;

/// Returns the figure heard at the beat inside the first reading's harmony, where it is the only reading offered
/// and the figure differs from it.
pub fn beat_figure_reading(
    heard: &Heard,
    offered: &[(KeyHypothesisId, Label)],
) -> Option<(KeyHypothesisId, Label)> {
    let [(holder, first)] = offered else { return None };
    figure_of(heard, (*holder, first)).filter(|(_, figure)| !is_new_six_four(figure, first))
}

/// Returns, beside other readings, the figure heard at the beat inside the first reading's harmony, where the
/// figure's bass is struck at the onset of the moment's beat as its lowest note, the figure is not offered yet,
/// and no reading after the first names the first reading's chord in another key. A bass struck on the beat is
/// the primary bass of the harmony there (Kostka, Payne and Almén 2023, pp. 115, 134); where the list already
/// asks in which key the chord is heard, a figure in one of those keys adds a second question to one answer. A
/// triad's six-four is offered beside a first reading alone too: a bass struck on the beat under the chord's root
/// and third is the bass of a cadential, passing or pedal six-four, or of the bass arpeggiated within the chord
/// (pp. 134–140).
pub fn struck_figure_reading(
    heard: &Heard,
    offered: &[(KeyHypothesisId, Label)],
) -> Option<(KeyHypothesisId, Label)> {
    let (&(holder, first), others) = offered.split_first()?;
    let is_in_other_key =
        |label: &Label| label.root == first.root && label.reference_key() != first.reference_key();
    if others.iter().any(|(_, label)| is_in_other_key(label)) {
        return None;
    }
    let figure = figure_of(heard, (holder, &first))?;
    if others.is_empty() && !is_new_six_four(&figure.1, &first) {
        return None;
    }
    let is_new = !offered.iter().any(|(_, label)| *label == figure.1);
    (is_new && is_struck_at_beat(heard, &figure.1)).then_some(figure)
}

/// Returns the figure heard at the beat inside the harmony of a reading, where it differs from the reading.
fn figure_of(heard: &Heard, (holder, first): (KeyHypothesisId, &Label)) -> Option<(KeyHypothesisId, Label)> {
    let figure = beat_figure(heard, holder)?;
    let quality = if is_dominant_seventh(figure.quality) || figure.quality == triad_of(first.quality) {
        figure.quality
    } else {
        first.quality
    };
    let chord = Chord::new(first.root, quality);
    let named = Chord::new(figure.root, figure.quality);
    let bass = named.members().nth(figure.inversion as usize)?;
    if !chord.members().any(|member| member == bass) {
        return None;
    }
    let label = Label::new(first.key, first.tonicized, chord, bass);
    let is_struck = || is_struck_at_beat(heard, &label) && is_chord_at_beat(heard);
    let is_left_out = is_new_six_four(&label, first) && !is_struck();
    (label != *first && !is_left_out).then_some((holder, label))
}

/// Reports whether a figure is a triad's six-four where the first reading is not one.
fn is_new_six_four(figure: &Label, first: &Label) -> bool {
    figure.inversion == 2 && figure.quality.triad().is_none() && first.inversion != 2
}

/// Reports whether the lowest note at the onset of the moment's beat is struck there and spelled as the bass of
/// `label`.
fn is_struck_at_beat(heard: &Heard, label: &Label) -> bool {
    heard.slices()[beat_onset(heard)].bass().is_some_and(|note| note.attacked && note.tpc == label.bass())
}

/// Reports whether the onset of the moment's beat sounds two pitch classes or more: a lone note there, such as a
/// melody note over a rest in the bass, is not heard as a bass.
fn is_chord_at_beat(heard: &Heard) -> bool {
    let mut classes: Vec<u8> =
        heard.slices()[beat_onset(heard)].notes.iter().map(|n| pitch_class(n.tpc)).collect();
    classes.sort_unstable();
    classes.dedup();
    classes.len() >= 2
}

/// Returns the slice at the onset of the moment's beat.
fn beat_onset(heard: &Heard) -> usize {
    let (slices, now) = (heard.slices(), heard.now());
    (0..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(now)
}

/// Reports whether a seventh chord is one whose seventh is commonly heard as a chord member over a dominant:
/// the dominant seventh and the two diminished sevenths.
fn is_dominant_seventh(quality: Quality) -> bool {
    matches!(quality, Quality::DominantSeventh | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh)
}
