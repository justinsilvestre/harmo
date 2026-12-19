//! Trial settings that each put back the alternative to one decision of docs/design/listener-state.md, try a
//! proposed revision of one, or turn on a change kept off because its blind sample did not support it, so
//! that the decision can be judged against it by a blind sample. All are off by default except the
//! trials that passed every check and were judged right where they act (`ALTERNATIVES_ON` in the search's
//! configuration). The rules that read them are reached without the search's configuration, so the search
//! sets them for the whole process as it starts (`set`); every piece of a run is analysed with the same
//! configuration.

use std::sync::atomic::{AtomicU64, Ordering};

/// The alternative to a decision, as a bit of `Config::listener_alternatives`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u128)]
pub enum Alternative {
    /// The notes of a chord foreign to the key held count toward a sign only while the chord sounds: up to the
    /// first new harmony whose bass lies outside the chord, within the look-ahead (KPA pp. 256, 304).
    SignWithinChord = 1 << 52,
    /// With `SignWithinChord`: they count from where the chord's notes began as well, back to the new harmony
    /// that began them, within the look-ahead before the slice.
    SignFromChordStart = 1 << 53,
    /// Decision 24: where the notes bear out no reading of the moment, the readings over the bass heard whose root
    /// has sounded are held, the members not yet heard being what is open; only where none is does the moment
    /// leave every reading in play. Where the notes state no chord, every reading in play is left, as before.
    OfferByRoot = 1 << 36,
}

/// The alternatives switched on, one bit for each: the low 64 bits and the high 64 bits.
static ON: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// Sets the alternatives switched on, one bit for each.
pub fn set(bits: u128) {
    ON[0].store(bits as u64, Ordering::Relaxed);
    ON[1].store((bits >> 64) as u64, Ordering::Relaxed);
}

/// The alternatives switched on, one bit for each.
pub fn bits() -> u128 {
    u128::from(ON[0].load(Ordering::Relaxed)) | u128::from(ON[1].load(Ordering::Relaxed)) << 64
}

/// Reports whether an alternative is switched on.
pub fn is_on(alternative: Alternative) -> bool {
    bits() & alternative as u128 != 0
}
