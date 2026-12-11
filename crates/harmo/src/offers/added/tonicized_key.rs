//! Round 63: adds to the keys offered at a moment the key that the best-scoring hypothesis's reading tonicizes, such
//! as G major for V/V in C major. The line between a tonicization and a modulation "is not clearly defined" (Kostka,
//! Payne and Almén 2023, p. 298), so the key that one analyst tonicizes another may write as the key of the moment.

use crate::heard::Heard;
use crate::offers::layer::LayerOffers;
use crate::offers::offer::pool::OfferPool;
use crate::theory::key::Key;

/// Adds to the keys offered at the moment, beyond the limit on keys offered, the key that the best-scoring
/// hypothesis's reading tonicizes, if it is an applied chord.
pub fn add_tonicized_key(offers: &mut LayerOffers, (heard, pool): (&Heard, &OfferPool)) {
    let Some(key) = tonicized_key(heard, pool) else { return };
    if !offers.keys.contains(&key) {
        offers.keys.push(key);
    }
}

/// Returns the key that the best-scoring hypothesis's reading of the moment tonicizes, if any.
pub fn tonicized_key(heard: &Heard, pool: &OfferPool) -> Option<Key> {
    let first = *pool.hypotheses.first()?;
    heard.reading_at(first, heard.now())?.tonicized
}
