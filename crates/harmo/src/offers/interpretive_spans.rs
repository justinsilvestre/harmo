//! How many spans of the reading ranked first at the end `analyze` marks as open to interpretation (`?`).
//!
//! A span is marked where the readings offered for its first slice are more than one: an open question answered both
//! ways, or readings held apart. What the states hold marks the span, not how close two readings score.
//!
//! `InterpretiveSpans::marked` keeps one entry for each of `MARGINS`, the form in which run files record the count;
//! every entry holds the same count.

use crate::engine::path::{SegmentReading, settled_segments};
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_holders;
use crate::score::slicing::Slice;
use serde::{Deserialize, Serialize};

/// The interpretive margins under which run files record the spans marked.
pub const MARGINS: [f32; 4] = [0.5, 1.0, 2.0, 4.0];

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct InterpretiveSpans {
    pub spans: u64,
    /// The spans marked, once for each of `MARGINS`.
    pub marked: [u64; MARGINS.len()],
}

impl InterpretiveSpans {
    pub fn merge(&mut self, other: &InterpretiveSpans) {
        self.spans += other.spans;
        (0..MARGINS.len()).for_each(|m| self.marked[m] += other.marked[m]);
    }
}

/// Counts the spans of the piece's first-ranked reading, and those marked.
pub fn interpretive_spans(analysis: &Analysis, slices: &[Slice], config: &OfferConfig) -> InterpretiveSpans {
    let mut counts = InterpretiveSpans::default();
    for segment in settled_segments(analysis, slices) {
        counts.spans += 1;
        let marked = is_interpretive(analysis, slices, &segment, config) as u64;
        counts.marked.iter_mut().for_each(|count| *count += marked);
    }
    counts
}

/// Reports whether the readings offered for the segment's first slice are more than one.
pub fn is_interpretive(
    analysis: &Analysis,
    slices: &[Slice],
    segment: &SegmentReading,
    config: &OfferConfig,
) -> bool {
    let heard = Heard::at(analysis, slices, segment.slices.0, config.offer_lag);
    OfferPool::for_offers(&heard, config).is_some_and(|pool| offered_holders(&heard, &pool, config).len() > 1)
}
