//! Round 66: adds to the chords offered at a moment the leading chord as heard at the moment itself, over the bass
//! that the beat has reached by then. A chord's inversion is decided by the member in the bass (Kostka, Payne and
//! Almén 2023, p. 43), and a segment's bass is decided over the whole segment, so the chord over the bass that the
//! beat has reached by the moment, where it differs from the segment's, is offered by no other rule.

use super::figure::BEAT_LEVEL;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::beat_figure::figure_between;
use crate::offers::config::OfferConfig;
use crate::offers::layer::{ChordName, LayerOffers};
use crate::offers::offer::pool::OfferPool;
use crate::pitch::pitch_class;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;

/// Adds to the chords offered at the moment, beyond the limit on chords offered, the chord of the best-scoring
/// hypothesis within the chord offer margin as heard over the bass at the moment.
pub fn add_moment_bass(offers: &mut LayerOffers, (heard, pool): (&Heard, &OfferPool), config: &OfferConfig) {
    let Some(first) = pool.within(heard, config.chord_offer_margin).next() else { return };
    let Some(chord) = moment_bass(heard, first) else { return };
    if !offers.chords.contains(&chord) {
        offers.chords.push(chord);
    }
}

/// Returns the hypothesis's harmony as heard at the moment, where the lowest note sounding then, under another pitch
/// class, is a member of its chord other than its bass, and no lower note has sounded since the onset of the beat:
/// that note as the bass, with the seventh only if it sounds at the moment. A triad's second inversion is left out,
/// since a six-four reached within the beat is mostly the inner note of a broken chord, heard blind as no bass; so is
/// a chord whose root and third are both silent at the moment, mostly where the hypothesis has not yet heard a new
/// harmony that the moment sounds.
pub fn moment_bass(heard: &Heard, hypothesis: KeyHypothesisId) -> Option<ChordName> {
    let segment = heard.segment_at(hypothesis, heard.now())?;
    let (slices, now) = (heard.slices(), heard.now());
    let slice = &slices[now];
    let bass = slice.bass()?;
    let mut classes: Vec<u8> = slice.notes.iter().map(|n| pitch_class(n.tpc)).collect();
    classes.sort_unstable();
    classes.dedup();
    let member = segment.heard.chord.member_index_enharmonic(bass.tpc)?;
    let chord = ChordName::of(&segment.label());
    if classes.len() < 2 || member as u8 == chord.inversion {
        return None;
    }
    let onset = (0..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(now);
    if (onset..now).any(|i| slices[i].bass().is_some_and(|b| b.midi < bass.midi)) {
        return None;
    }
    let figure =
        ChordName::of(&figure_between(slices, segment.label(), (slice.start, slice.start + slice.duration)));
    let is_triad_six_four = figure.inversion == 2 && is_triad(figure.quality);
    let named = Chord::new(figure.root, figure.quality);
    let defining = named.members().take(2).map(pitch_class).collect::<Vec<_>>();
    let is_named = classes.iter().any(|class| defining.contains(class));
    (figure != chord && !is_triad_six_four && is_named).then_some(figure)
}

/// Returns the first reading offered, in its key, as heard over the bass at the moment (see `moment_bass`), with its
/// holder, where that chord has the first reading's root and is not offered yet.
pub fn moment_bass_reading(
    heard: &Heard,
    offered: &[(KeyHypothesisId, Label)],
) -> Option<(KeyHypothesisId, Label)> {
    let &(holder, first) = offered.first()?;
    let figure = moment_bass(heard, holder)?;
    if figure.root != first.root {
        return None;
    }
    let chord = Chord::new(figure.root, figure.quality);
    let bass = chord.members().nth(figure.inversion as usize)?;
    let label = Label::new(first.key, first.tonicized, chord, bass);
    (!offered.iter().any(|(_, seen)| *seen == label)).then_some((holder, label))
}

fn is_triad(quality: Quality) -> bool {
    quality.triad().is_none()
}
