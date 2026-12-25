//! What decides the readings offered for a moment: the pool of states they are offered from, the filter that leaves
//! out a chord not yet in play, and the offer rule that names a common chord in the key its interpretation turns to.
//! Only what is offered changes: the search and the readings it holds stay the same.

pub mod common_chord;
pub mod filter;
pub mod pool;

use crate::engine::rule::Citation;
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001,
};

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
    summary: "Offers the reading's chord in a key that its interpretation turns to after the moment and goes on in until it \
              is a key area, where every chord up to the turn belongs to both keys and no note tells the key held from the \
              new one: the change of key placed at a common chord before its sign. Also in a key tonicized around the chord, \
              where the chord leads into its sign or follows its tonic with nothing yet telling the key held from it.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 304 (back up one chord from the point of modulation; the same chord followed by a cadence in the first key is no pivot, example 18-5)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 371; p. 386 (extended tonicizations, whose chords may be labeled in the tonicized key)",
        },
        Citation { source: TEMPERLEY_2001, locator: "p. 217" },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 251 (several common chords as a pivot area); p. 250 (a likely pivot is the chord just before the first dominant in the new key)",
        },
    ],
    provenance: "docs/design/listener-state.md, decision 6",
}];
