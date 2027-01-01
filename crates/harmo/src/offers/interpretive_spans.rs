//! Whether `analyze` marks a span of the main line with `?`, for other readings offered.
//!
//! A span is marked where the readings offered for its first slice are more than one: an open question answered both
//! ways, or readings held apart. What the states hold marks the span.

use crate::engine::path::SegmentReading;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offered::holders::listing;
use crate::score::slicing::Slice;

/// Reports whether the readings offered for the segment's first slice are more than one.
pub fn is_interpretive(
    analysis: &Analysis,
    slices: &[Slice],
    segment: &SegmentReading,
    config: &OfferConfig,
) -> bool {
    let heard = Heard::at(analysis, slices, segment.slices.0, config.offer_lag);
    listing(&heard, config).is_some_and(|listing| listing.given().len() > 1)
}
