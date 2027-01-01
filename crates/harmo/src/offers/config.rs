//! The settings of the search and of what it offers at each moment.

use super::offer::filter::OfferFilter;
use crate::engine::search::Config;

#[derive(Clone, Debug)]
pub struct OfferConfig {
    pub engine: Config,
    /// Readings are offered as the states stood this many quarter notes after the moment in question,
    /// modeling a listener who has heard a little further.
    pub offer_lag: f64,
    /// The readings offered count as settled as the states stood this many quarter notes after the moment.
    pub settled_lag: f64,
    /// Which readings are left out of those offered (see `offer::filter`).
    pub offer_filter: OfferFilter,
    /// Whether a common chord is offered in the key its interpretation turns to after the moment, before the sign
    /// of that key (`offer.common_chord_before_sign`, decision 6). Always on; no setting names it. It is the hook of
    /// `harmo probe-added-keys`, which turns it off to attribute the keys offered to that rule.
    pub common_chord_before_sign: bool,
    /// Puts the states and pasts of each offering pool in another order, given by this seed, before anything is
    /// offered from it; the checks take the hypotheses held in another order (`slice_offers` in harmo-bench). A test
    /// of the checks offers so, to show that no figure or verdict depends on the order in which the pool holds its
    /// hypotheses, which carries no preference (docs/measures.md, "Keeping a change"). `None` keeps the pool's own
    /// order.
    pub pool_order: Option<u64>,
    /// Whether a moment keeps the key in which it was first heard where that key had shown itself (`offered::kept_key`). Always on; no
    /// setting names it. `kept_key` turns it off to hear how later music alone would order the keys.
    pub keeps_keys: bool,
}

/// The default delay, in quarter notes, after which readings are offered at the time.
pub const OFFER_LAG: f64 = 2.0;

/// The default delay, in quarter notes, at which the readings offered count as settled: two bars of 4/4.
pub const SETTLED_LAG: f64 = 8.0;

/// The settings that decide which readings are offered at a moment, once the search is over.
pub type ReadingsBy = (OfferFilter, bool, Option<u64>);

/// The settings that decide which readings are offered at a moment and in which order, with whether a moment keeps its key.
pub type OffersBy = (ReadingsBy, bool);

impl OfferConfig {
    pub fn offers(&self) -> OffersBy {
        (self.readings(), self.keeps_keys)
    }

    /// What decides the readings offered, and how they are ranked before the listener goes back: the key that a moment keeps has no
    /// part in either.
    pub fn readings(&self) -> ReadingsBy {
        (self.offer_filter, self.common_chord_before_sign, self.pool_order)
    }

    /// Returns the configuration with which no moment keeps the key in which it was first heard.
    pub fn unkept(&self) -> OfferConfig {
        OfferConfig { keeps_keys: false, ..self.clone() }
    }

    /// Returns the configuration that offers readings as they stand once settled, `settled_lag` quarter notes
    /// after the moment.
    pub fn settled(&self) -> OfferConfig {
        OfferConfig { offer_lag: self.settled_lag, ..self.clone() }
    }
}

impl Default for OfferConfig {
    fn default() -> OfferConfig {
        OfferConfig {
            engine: Config::default(),
            offer_lag: OFFER_LAG,
            settled_lag: SETTLED_LAG,
            offer_filter: OfferFilter::UnheardRootOrSeventhInPlace,
            common_chord_before_sign: true,
            pool_order: None,
            keeps_keys: true,
        }
    }
}
