//! The settings of the search and of what it offers at each moment.

use super::layer::LayerLimits;
use super::offer::filter::OfferFilter;
use super::offer::related_keys::RelatedKeyOffers;
use super::offer::{OFFER_RULES, PIVOT_RULES};
use crate::engine::search::Config;
use crate::heard::Heard;
use crate::readers::phrase::score::{WEIGHTS, Weights};

#[derive(Clone, Debug)]
pub struct OfferConfig {
    pub engine: Config,
    /// At most this many distinct readings are offered...
    pub offer_count: usize,
    /// ...taken from the hypotheses within this score margin of the best.
    pub offer_margin: f32,
    /// Readings are offered as the beam stood this many quarter notes after the moment in question,
    /// modeling a listener who has heard a little further.
    pub offer_lag: f64,
    /// The readings offered are judged, for the figures that decide whether a change is kept,
    /// as the beam stood this many quarter notes after the moment: once they have settled.
    pub settled_lag: f64,
    /// When keys are offered on their own (see `layer_offers`), the most a key's shortfall may be.
    pub key_offer_margin: f32,
    /// When chords are offered on their own, the most a chord's shortfall may be.
    pub chord_offer_margin: f32,
    /// When numerals are built from the keys and chords offered,
    /// the most their combined shortfall may be.
    pub numeral_offer_margin: f32,
    /// A span is marked open to interpretation when the joint list offered for its first slice,
    /// taken within this margin instead of the offer margin, holds another reading.
    pub interpretive_margin: f32,
    /// Which alternatives are left out of the joint list (see `offer::filter`).
    pub offer_filter: OfferFilter,
    /// Which readings in a closely related key are offered beyond the offer margin (see `offer::related_keys`).
    pub related_key_offers: RelatedKeyOffers,
    /// Where readings are offered once settled, the delay after the moment at which they were first offered,
    /// whose readings of the first reading's chord in another key, or of its harmony at another level of detail,
    /// are recalled (see `offer::recalled::key` and `offer::recalled::chord`).
    pub recall_lag: Option<f64>,
    /// The offer rules switched off, one bit each, by their place in `OFFER_RULES`.
    pub offer_rules_off: u16,
    /// Where set, the most hearings merged away at a new chord that are offered, at the end of the list, after
    /// the readings held in the beam or beside it and those the offer rules add; where unset, they are ranked
    /// among the held readings by their standing.
    pub merged_offers: Option<usize>,
    /// In the search that holds a listener state, whether what is offered, whether a span is marked open and whether
    /// its key is open come from the states held rather than from score (see `offered::by_states`).
    pub offer_by_states: bool,
    /// The weights by which the phrase reader divides the readings offered into phrases, where the listener states do
    /// not offer them (see `offered::closure`).
    pub phrase_weights: Weights,
    /// In the search that holds a listener state, puts the states and pasts of each offering pool in another order,
    /// given by this seed, before anything is offered from it; in either search, the checks take the hypotheses held
    /// in another order (`slice_offers` in harmo-bench). A test of the checks offers so, to show that no figure or
    /// verdict depends on the order in which the pool holds its hypotheses, which in that search carries no
    /// preference (docs/measures.md, "Keeping a change"). The default engine's pool is ranked by score, and the
    /// order of the hypotheses that score alike decides what it offers; it is left as it is. `None` keeps the
    /// pool's own order.
    pub pool_order: Option<u64>,
}

/// The default delay, in quarter notes, at which the readings offered are judged once settled: two bars of 4/4.
pub const SETTLED_LAG: f64 = 8.0;

impl OfferConfig {
    /// Returns the configuration that offers readings as they stand once settled, `settled_lag` quarter notes
    /// after the moment, recalling those offered `offer_lag` quarter notes after it.
    pub fn settled(&self) -> OfferConfig {
        OfferConfig { offer_lag: self.settled_lag, recall_lag: Some(self.offer_lag), ..self.clone() }
    }

    /// Reports whether the offer rule at `index` in `OFFER_RULES` is switched on.
    pub fn offers_by(&self, index: usize) -> bool {
        self.offer_rules_off & (1 << index) == 0
    }

    /// Switches the offer rule at `index` in `OFFER_RULES` on or off.
    pub fn switch_offer_rule(&mut self, index: usize, on: bool) {
        let bit = 1 << index;
        self.offer_rules_off = if on { self.offer_rules_off & !bit } else { self.offer_rules_off | bit };
    }

    /// Returns the configuration with the offer rules that place a change of key at another chord switched off.
    pub fn without_pivot_rules(&self) -> OfferConfig {
        let mut config = self.clone();
        for (index, rule) in OFFER_RULES.iter().enumerate() {
            if PIVOT_RULES.contains(&rule.id) {
                config.switch_offer_rule(index, false);
            }
        }
        config
    }

    /// Reports whether the readings of the moment heard are offered by the listener states: with `offer_by_states`
    /// set, in the search that holds a listener state.
    pub fn offers_by_states(&self, heard: &Heard) -> bool {
        self.offer_by_states && heard.merged().at_every_slice
    }

    pub fn layer_limits(&self) -> LayerLimits {
        LayerLimits {
            count: self.offer_count,
            key_margin: self.key_offer_margin,
            chord_margin: self.chord_offer_margin,
            numeral_margin: self.numeral_offer_margin,
        }
    }
}

impl Default for OfferConfig {
    fn default() -> OfferConfig {
        OfferConfig {
            engine: Config::default(),
            // The margins were chosen from the calibration on `tune`, as docs/search.md's Settings records:
            // the offer margins at a match rate of 2%, the interpretive margin at 5%.
            // The chord margin was then narrowed from 2.5 to 2.0 to hold the mean number of chords offered
            // when the figure heard at the beat joined them.
            offer_count: 4,
            offer_margin: 1.75,
            offer_lag: 2.0,
            settled_lag: SETTLED_LAG,
            key_offer_margin: 2.5,
            chord_offer_margin: 2.0,
            numeral_offer_margin: 1.75,
            interpretive_margin: 1.0,
            offer_filter: OfferFilter::UnheardRootOrSeventhInPlace,
            related_key_offers: RelatedKeyOffers::Tonicization,
            recall_lag: None,
            offer_rules_off: 0,
            merged_offers: Some(1),
            offer_by_states: false,
            phrase_weights: WEIGHTS,
            pool_order: None,
        }
    }
}
