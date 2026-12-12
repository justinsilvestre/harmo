//! How many spans of the reading ranked first at the end `analyze` would mark as open to interpretation (`?`)
//! at several interpretive margins.
//!
//! A span is marked when the joint list of readings for its first slice,
//! taken within the interpretive margin, holds a reading other than its own. In the search that holds a listener
//! state, it is marked where the readings offered for its first slice are more than one, at every margin.
//! A reading here is the label with the category of the chord in its key.

use super::offer::pool::OfferPool;
use crate::engine::model::{Category, KeyHypothesisId};
use crate::engine::path::{SegmentReading, settled_segments};
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offered::holders::offered_holders;
use crate::score::slicing::Slice;
use crate::theory::label::Label;
use serde::{Deserialize, Serialize};

/// The interpretive margins at which spans are counted.
pub const MARGINS: [f32; 4] = [0.5, 1.0, 2.0, 4.0];

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct InterpretiveSpans {
    pub spans: u64,
    /// The spans marked at each of `MARGINS`.
    pub marked: [u64; MARGINS.len()],
}

impl InterpretiveSpans {
    pub fn merge(&mut self, other: &InterpretiveSpans) {
        self.spans += other.spans;
        (0..MARGINS.len()).for_each(|m| self.marked[m] += other.marked[m]);
    }
}

/// Counts the spans of the piece's first-ranked reading, and those marked at each margin.
pub fn interpretive_spans(analysis: &Analysis, slices: &[Slice], config: &OfferConfig) -> InterpretiveSpans {
    let mut counts = InterpretiveSpans::default();
    for segment in settled_segments(analysis, slices) {
        counts.spans += 1;
        for (m, &margin) in MARGINS.iter().enumerate() {
            let config = OfferConfig { interpretive_margin: margin, ..config.clone() };
            counts.marked[m] += is_interpretive(analysis, slices, &segment, &config) as u64;
        }
    }
    counts
}

/// Reports whether the joint list for the segment's first slice, taken within the interpretive margin,
/// holds another reading.
pub fn is_interpretive(
    analysis: &Analysis,
    slices: &[Slice],
    segment: &SegmentReading,
    config: &OfferConfig,
) -> bool {
    let at = segment.slices.0;
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    if config.offers_by_states(&heard) {
        return holds_more_than_one_reading(&heard, config);
    }
    let Some(pool) = heard.latest_beam().and_then(|beam| OfferPool::of_beam(&heard, beam)) else {
        return false;
    };
    let own = (segment.label, segment.reading.function.category);
    let category = |holder| heard.segment_at(holder, at).map_or(Category::Diatonic, |s| s.function.category);
    let reading = |(holder, label): (KeyHypothesisId, Label)| (label, category(holder));
    let config = OfferConfig {
        offer_margin: config.interpretive_margin,
        related_key_offers: super::offer::related_keys::RelatedKeyOffers::Off,
        ..config.clone()
    };
    offered_holders(&heard, &pool, &config).into_iter().map(reading).any(|offer| offer != own)
}

/// Reports whether the readings offered for the moment heard, in the search that holds a listener state, are more
/// than one: an open question answered both ways, or readings held apart. What the states hold marks the span, not
/// how close two readings score.
fn holds_more_than_one_reading(heard: &Heard, config: &OfferConfig) -> bool {
    OfferPool::for_offers(heard, config).is_some_and(|pool| offered_holders(heard, &pool, config).len() > 1)
}
