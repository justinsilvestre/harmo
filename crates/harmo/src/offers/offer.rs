//! What decides the readings offered for a moment: the pool of states they are offered from, the filter that leaves
//! out a chord not yet in play, and the offer rules that name a chord in a key that comes after it.
//! Only what is offered changes: the search and the readings it holds stay the same.

pub mod common_chord;
pub mod filter;
pub mod pool;

use crate::engine::rule::Citation;
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023,
    TEMPERLEY_2001,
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

/// The offer rule that names a chord in the key to whose dominant it leads (`offers::order::led_to`).
pub const LEADS_TO_DOMINANT: &str = "offer.leads_to_dominant";

/// The offer rule that names a chord as applied to the one it goes to, in that one's key (`offers::order::applied_to`).
pub const LEADS_TO_CHORD: &str = "offer.leads_to_chord";

/// The offer rule that names a chord as another that sounds like it, by the chord it goes to (`offers::order::by_resolution`).
pub const BY_RESOLUTION: &str = "offer.by_resolution";
/// The offer rule that names a chord by way of the degree whose dominant it prepares (`offers::order::preparing`).
pub const PREPARES_APPLIED: &str = "offer.prepares_applied";
/// The offer rule that names a chord from the home key that goes on beneath the key visited (`offers::offered::from_home`).
pub const FROM_HOME: &str = "offer.from_home";

/// The offer rule that names a chord over its real bass, where the lowest note of the moment may not be it (`offers::order::real_bass`).
pub const REAL_BASS: &str = "offer.real_bass";

/// The offer rule that names a chord that goes on through the one heard first (`offers::order::goes_on`).
pub const GOES_ON: &str = "offer.goes_on";

/// The offer rule that names the dominant from the six-four that delays it (`offers::order::delayed`).
pub const DELAYED_DOMINANT: &str = "offer.delayed_dominant";

/// The offer rule that names a tonic or dominant triad by its root alone (`offers::order::bare_root`).
pub const BARE_ROOT: &str = "offer.bare_root";

/// Every offer rule.
pub const OFFER_RULES: &[OfferRule] = &[
    OfferRule {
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
    },
    OfferRule {
        id: LEADS_TO_DOMINANT,
        summary: "Offers the chord in a key too whose dominant follows and has shown itself, by going to its tonic or VI, \
                  after a six-four, or by a rest or a whole measure on it, where \
                  the chord only interrupts music heard in that key, or comes just before the first of it, and the key \
                  has every chord on the way.",
        citations: &[
            Citation { source: ALDWELL_SCHACHTER_CADWALLADER_2019, locator: "pp. 248–249" },
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 147, 256, 286, 304" },
            Citation { source: CAPLIN_2024, locator: "p. 102" },
        ],
        provenance: "docs/design/listener-state.md, decision 66",
    },
    OfferRule {
        id: LEADS_TO_CHORD,
        summary: "Offers the chord in the key too in which the one that it goes to as a dominant is ranked first, as that key's dominant or applied to the degree, \
                  whether or not that key was in play when it sounded.",
        citations: &[
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 256, 283" },
            Citation { source: ALDWELL_SCHACHTER_CADWALLADER_2019, locator: "p. 248" },
        ],
        provenance: "docs/design/listener-state.md, decision 69",
    },
    OfferRule {
        id: BY_RESOLUTION,
        summary: "Offers a diminished or dominant seventh chord also as the diminished seventh or German sixth that sounds like it, where the \
                  chord that follows is the goal of that one and not of the chord as it is written.",
        citations: &[Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 404–407" }],
        provenance: "docs/design/listener-state.md, decision 71",
    },
    OfferRule {
        id: PREPARES_APPLIED,
        summary: "Offers a chord that goes to an applied dominant by way of the degree to which that one is applied too: as its ii, \
                  its IV or its augmented sixth chord, or as the six-four on its tonic that delays the dominant over the same bass.",
        citations: &[
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 289–290, 297" },
            Citation { source: BURSTEIN_STRAUS_2016, locator: "p. 386" },
        ],
        provenance: "docs/design/listener-state.md, decision 76",
    },
    OfferRule {
        id: REAL_BASS,
        summary: "Offers the chord ranked first over its real bass too: where it goes on while its bass moves through its notes, over the \
                  lowest of them, and over its root where that is struck on the strongest beat and sounds longest; where it is a \
                  six-four over a pedal point, in root position. A chord that was ranked first over its root and may still be held \
                  under the one ranked first now is offered over that root.",
        citations: &[
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 115, 134, 139–140, 210" },
            Citation { source: BURSTEIN_STRAUS_2016, locator: "p. 338" },
        ],
        provenance: "docs/design/listener-state.md, decisions 78 and 79",
    },
    OfferRule {
        id: GOES_ON,
        summary: "Offers a chord that is ranked first at another moment and may be heard at this one too: on the beat in which the \
                  moment lies or a stronger beat before it, or before the moment and after it with chords on weaker beats between, \
                  where the notes of the moment may only embellish it; before a line goes on alone, or a silence comes; or later in \
                  the beat, where the moment holds only notes of the chord.",
        citations: &[
            Citation { source: BURSTEIN_STRAUS_2016, locator: "pp. 83, 331, 338" },
            Citation { source: TEMPERLEY_2001, locator: "pp. 151, 153, 159" },
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 213" },
        ],
        provenance: "docs/design/listener-state.md, decision 80",
    },
    OfferRule {
        id: DELAYED_DOMINANT,
        summary: "Offers the dominant from the tonic six-four that delays it, where the six-four is ranked first and the next other \
                  chord is that dominant in root position, on a beat no stronger than the six-four's.",
        citations: &[Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 135, 286" }],
        provenance: "docs/design/listener-state.md, decision 82",
    },
    OfferRule {
        id: BARE_ROOT,
        summary: "Offers the tonic or dominant triad of the key ranked first where only its root sounds, or its root and its fifth: a \
                  line alone or in octaves, or an incomplete chord, states it so. It may last from a stronger beat, as long as the \
                  notes go on by step to its notes. Right after the dominant of another key, that key's tonic is offered so too.",
        citations: &[
            Citation { source: CAPLIN_2024, locator: "pp. 114–115" },
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 222" },
            Citation { source: TEMPERLEY_2001, locator: "p. 159" },
        ],
        provenance: "docs/design/listener-state.md, decision 81",
    },
    OfferRule {
        id: FROM_HOME,
        summary: "Offers the chord ranked first in a key visited in the home key too, once the listener knows which key that is: it \
                  went on beneath, and the key visited is that of one of its degrees.",
        citations: &[
            Citation { source: ALDWELL_SCHACHTER_CADWALLADER_2019, locator: "pp. 246, 252" },
            Citation { source: BURSTEIN_STRAUS_2016, locator: "p. 386" },
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 256, 289–290" },
        ],
        provenance: "docs/design/listener-state.md, decision 70",
    },
];
