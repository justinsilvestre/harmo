//! Whether `analyze` marks a span of the reading ranked first at the end as open to interpretation (`?`).
//!
//! A span is marked where the readings offered for its first slice are more than one: an open question answered both
//! ways, or readings held apart. What the states hold marks the span.

use crate::engine::path::SegmentReading;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_holders;
use crate::score::slicing::Slice;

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
