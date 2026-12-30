//! The key that a moment keeps whatever comes later, since it had shown itself as the moment was first heard.

use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offered::holders::{Listing, listing};
use crate::offers::order::key_index;
use crate::pitch::pitch_class;
use crate::theory::chord::Quality;
use crate::theory::label::Label;
use std::sync::Arc;

/// The key in which a moment was first heard, which it keeps, since its dominant goes to its tonic in the stay around the moment, the
/// music that was first heard in it without a break.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptKey {
    pub key: usize,
    /// The slice at which that tonic is heard, the moment or a later one.
    pub tonic: usize,
}

/// The key that the moment keeps, where what comes after it was first heard would put another first.
pub fn kept_key(heard: &Heard, config: &OfferConfig) -> Option<KeptKey> {
    let first = First { heard, config };
    let now = heard.now();
    if first.of(now).last() == heard.last() {
        return None;
    }
    let key = first.only_key(now)?;
    let unkept = OfferConfig { keeps_keys: false, ..config.clone() };
    if is_first(&*listing(heard, &unkept)?, key) {
        return None;
    }
    first.cadence(key).map(|tonic| KeptKey { key, tonic })
}

/// The slices as each was first heard, once its readings had settled.
struct First<'a> {
    heard: &'a Heard<'a>,
    config: &'a OfferConfig,
}

impl<'a> First<'a> {
    fn of(&self, at: usize) -> Heard<'a> {
        self.heard.when(at, self.config.settled_lag)
    }

    /// The readings of a slice, if it has any.
    fn readings(&self, at: usize) -> Option<Arc<Listing>> {
        listing(&self.of(at), self.config).filter(|listing| listing.ranked_first().next().is_some())
    }

    /// The key of the readings ranked first at a slice, if they share one.
    fn only_key(&self, at: usize) -> Option<usize> {
        let listing = self.readings(at)?;
        let key = key_of(&listing.ranked_first().next()?);
        listing.ranked_first().all(|label| key_of(&label) == key).then_some(key)
    }

    /// The slices of the stay in `key` after the moment, in their order, with their readings.
    fn after(&self, key: usize) -> impl Iterator<Item = (usize, Arc<Listing>)> {
        self.stay(self.heard.now() + 1..=self.heard.last(), key)
    }

    /// The slices of the stay in `key` before the moment, from the last back.
    fn before(&self, key: usize) -> impl Iterator<Item = (usize, Arc<Listing>)> {
        self.stay((0..self.heard.now()).rev(), key)
    }

    /// The slices from the first of `slices` on that have readings, as long as one in `key` is ranked first.
    fn stay(
        &self,
        slices: impl Iterator<Item = usize>,
        key: usize,
    ) -> impl Iterator<Item = (usize, Arc<Listing>)> {
        let heard = slices.filter_map(|at| Some((at, self.readings(at)?)));
        heard.take_while(move |(_, listing)| is_first(listing, key))
    }

    /// The first tonic of `key`, at the moment or later in the stay, that its dominant goes to, both in root position.
    fn cadence(&self, key: usize) -> Option<usize> {
        let now = self.heard.now();
        let mut last = self.before(key).next().map(|(_, listing)| listing);
        let here = self.readings(now).map(|listing| (now, listing));
        for (at, listing) in here.into_iter().chain(self.after(key)) {
            let is_after_dominant = last.is_some_and(|last| is_on(&last, key, DOMINANT));
            if is_after_dominant && is_on(&listing, key, TONIC) {
                return Some(at);
            }
            last = Some(listing);
        }
        None
    }
}

/// How many semitones the root of a chord lies above the tonic, and the qualities it may have.
type OnDegree = (u8, &'static [Quality]);
const TONIC: OnDegree = (0, &[Quality::Major, Quality::Minor]);
const DOMINANT: OnDegree = (7, &[Quality::Major, Quality::DominantSeventh]);

/// Whether a reading ranked first is that chord of `key`, in root position.
fn is_on(listing: &Listing, key: usize, (above, qualities): OnDegree) -> bool {
    let is_it = |label: Label| {
        key_of(&label) == key
            && label.tonicized.is_none()
            && label.inversion == 0
            && (pitch_class(label.root) + 12 - pitch_class(label.key.tonic)) % 12 == above
            && qualities.contains(&label.quality)
    };
    listing.ranked_first().any(is_it)
}

fn is_first(listing: &Listing, key: usize) -> bool {
    listing.ranked_first().any(|label| key_of(&label) == key)
}

fn key_of(label: &Label) -> usize {
    key_index(pitch_class(label.key.tonic), label.key.mode)
}
