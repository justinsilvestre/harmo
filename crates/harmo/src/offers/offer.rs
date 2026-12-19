//! What decides the readings offered for a moment: the pool of states they are offered from, the filter that leaves
//! out a chord not yet in play, and the offer rule that names a common chord in the key its interpretation turns to.
//! Only what is offered changes: the search and the readings it holds stay the same.

pub mod common_chord;
pub mod filter;
pub mod pool;

use crate::engine::rule::Citation;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};

/// An offer rule: one kind of reading added to those that the states hold.
pub struct OfferRule {
    /// The rule's id, by which it is switched off as a setting with the value 0.
    pub id: &'static str,
    pub summary: &'static str,
    pub citations: &'static [Citation],
    /// What measured the rule's worth, with the commits or samples that did.
    pub provenance: &'static str,
}

/// The offer rule that names a common chord before the sign of the key it turns to (`common_chord`).
pub const COMMON_CHORD_BEFORE_SIGN: &str = "offer.common_chord_before_sign";

/// Every offer rule.
pub const OFFER_RULES: &[OfferRule] = &[OfferRule {
    id: COMMON_CHORD_BEFORE_SIGN,
    summary: "Offers the reading's chord in the key its interpretation turns to after the moment, where the \
              moment's chord and every chord before the first chord heard in that key are diatonic in both keys: \
              the change of key placed at a common chord before its sign.",
    citations: &[
        Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 304" },
        Citation { source: BURSTEIN_STRAUS_2016, locator: "p. 371" },
        Citation { source: TEMPERLEY_2001, locator: "p. 217" },
    ],
    provenance: "docs/design/listener-state.md, decision 6",
}];
