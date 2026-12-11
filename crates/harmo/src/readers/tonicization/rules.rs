//! The judgments that tell a tonicization from a change of key, each with its sources.
//!
//! These rules read a finished reading after the search and add nothing to any score.

use crate::engine::rule::Citation;
use crate::readers::ReaderRule;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023};

pub const APPLIED_CHORDS: ReaderRule = ReaderRule {
    id: "tonicization.applied_chords",
    summary: "A chord applied to a degree of the key, such as V7/V or vii°/ii, treats that degree for a \
              moment as a tonic: it tonicizes it, and the key does not change. The chords of a \
              tonicization are written relative to the tonicized key: the chords applied to it and, \
              after a root-position V or V7 applied to it, its tonic triad in root position, which \
              together make an authentic cadential progression in that key. A tonic reached from an \
              inverted dominant or a leading-tone chord is a chord of the main key only. Neighboring \
              chords written relative to the same key form one tonicization.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 256 (a chord whose function belongs more closely to another key is a secondary function; it tonicizes the chord it leads to, but a change of tonic has not taken place)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "pp. 341, 356 (a tonicization momentarily treats a note other than the tonic as though it were the tonic; applied chords tonicize the chord to which they are applied)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 386 (the chords within an extended tonicization may be labeled in relation to the tonicized key)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 121, note 198 (a dominant reached from its own inverted dominant ends a half cadence of the main key, not a cadence in the dominant's key)",
        },
    ],
};

pub const BRIEF_KEY_AREA: ReaderRule = ReaderRule {
    id: "tonicization.brief_key_area",
    summary: "A stretch that a reading writes in another key is a tonicization within the key around it, \
              and not a modulation, when the reading comes into it from one key, goes back to that key \
              at once, and does not confirm the key between. A key is confirmed when a root-position V \
              or V7 goes to its root-position tonic triad and the music then goes on in that key to a \
              chord on another root. The sources draw no sharp line between the two and say that \
              listeners differ; they agree that a modulation is confirmed by a cadence and continues in \
              the new key, and that a tonicization does neither. A change to the key on the same tonic \
              is a change of mode and tonicizes nothing.",
    citations: &[
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 374 (a modulation is long and substantial and, most importantly, confirmed with a cadence; a change of key is a tonicization if it is brief and not confirmed with a cadence; there is no strict dividing line)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 298–299 (the line between modulation and tonicization is not clearly defined; one passage analyzed both ways, with no right or wrong)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 256, 315 (a passage that goes on in the new key is a modulation; modulations that return to the first key immediately might more properly be called tonicizations)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 588, 591 (a modulation's new tonic is confirmed by a cadence; a tonicization's is not)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 121–122 (a cadence in the dominant's key followed at once by the old key is also heard as a half cadence of the old key)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 300 (a change of mode keeps the keynote and is not a modulation)",
        },
    ],
};

/// Every judgment about tonicizations.
pub const TONICIZATION_RULES: &[ReaderRule] = &[APPLIED_CHORDS, BRIEF_KEY_AREA];
