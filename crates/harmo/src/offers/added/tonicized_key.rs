//! The key that a reading tonicizes, such
//! as G major for V/V in C major. The line between a tonicization and a modulation "is not clearly defined" (Kostka,
//! Payne and Almén 2023, p. 298), so the key that one analyst tonicizes another may write as the key of the moment.

use crate::heard::Heard;
use crate::offers::offer::pool::OfferPool;
use crate::theory::key::Key;

/// Returns the key that the first hypothesis's reading of the moment tonicizes, if any.
pub fn tonicized_key(heard: &Heard, pool: &OfferPool) -> Option<Key> {
    let first = pool.hypotheses().next()?;
    heard.reading_at(first, heard.now())?.tonicized
}
