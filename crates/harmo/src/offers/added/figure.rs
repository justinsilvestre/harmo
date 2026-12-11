//! Round 30: adds to the chords offered at a moment the figure heard at the beat
//! inside the leading harmony, as a rival chord that takes no place in the beam.
//! A figure is the chord member in the bass and whether the seventh sounds;
//! the harmony (key, root and triad) is that of a hypothesis the offers are drawn from.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::beat_figure::figure_between;
use crate::offers::config::OfferConfig;
use crate::offers::layer::{ChordName, LayerOffers};
use crate::offers::offer::pool::OfferPool;

/// The metric level from which a slice's onset counts as a beat.
pub const BEAT_LEVEL: u8 = 2;

/// Adds to the chords offered at the moment the figure heard at the beat inside the harmony of the
/// best-scoring hypothesis within the chord offer margin, beyond the limit on chords offered.
pub fn add_figures(offers: &mut LayerOffers, (heard, pool): (&Heard, &OfferPool), config: &OfferConfig) {
    let mut hypotheses = pool.within(heard, config.chord_offer_margin);
    let Some(chord) = hypotheses.find_map(|hypothesis| beat_figure(heard, hypothesis)) else {
        return;
    };
    if !offers.chords.contains(&chord) {
        offers.chords.push(chord);
    }
}

/// Returns the figure heard at the beat of the slice heard now inside the hypothesis's harmony,
/// if it has a segment then.
pub fn beat_figure(heard: &Heard, hypothesis: KeyHypothesisId) -> Option<ChordName> {
    let segment = heard.segment_at(hypothesis, heard.now())?;
    let window = beat_window(heard, segment.heard.start as usize);
    Some(ChordName::of(&figure_between(heard.slices(), segment.label(), window)))
}

/// Returns the span in which the beat's figure is read: from the beat's onset, or the segment's start
/// if later, to the end of the slice at the moment, cut at two quarter notes after the onset.
/// The rest of the beat has yet to sound at the moment.
fn beat_window(heard: &Heard, segment_start: usize) -> (f64, f64) {
    let (slices, now) = (heard.slices(), heard.now());
    let onset =
        (segment_start..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(segment_start);
    let end = slices[now].start + slices[now].duration;
    (slices[onset].start, end.min(slices[onset].start + 2.0))
}
