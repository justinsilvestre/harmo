//! The judgments that find the pivot chord of a key change, each with its sources.
//!
//! These rules read a finished reading after the search and add nothing to any score.

use crate::engine::rule::Citation;
use crate::readers::ReaderRule;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023};

pub const POINT_OF_MODULATION: ReaderRule = ReaderRule {
    id: "modulation.point_of_modulation",
    summary: "The point of modulation is the first chord that belongs to the new key and not to the old \
              one: the first chord read in the new key that is not diatonic in both keys. A reading may \
              enter the new key earlier, on a chord that both keys share. When every chord read in the \
              new key belongs to both keys, the first of them is the point of modulation.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "p. 304 (the point of modulation is the first chord that functions more naturally in the second key than in the first; often it contains an accidental not found in the first key)",
    }],
};

pub const PIVOT_CHORD: ReaderRule = ReaderRule {
    id: "modulation.pivot_chord",
    summary: "A pivot chord, or common chord, is a chord that belongs to both keys of a modulation: every \
              note of it lies in both keys' scales, the major scale or, in minor, the ascending or \
              descending melodic minor scale. It is first heard as a chord of the old key and then \
              understood as a chord of the new one, which makes the change of key smooth. The pivot chord \
              of a key change is the chord directly before the point of modulation, when that chord \
              belongs to both keys. It is written with a Roman numeral in each key, such as C: IV = G: I.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 302–303 (most modulations pass through one or more chords common to both keys, which serve as a hinge or pivot; the diatonic triads common to two keys)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 304 (back up one chord from the point of modulation: if there is a diatonic common chord, it should be in this position)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 371 (a harmony heard within the first key is reinterpreted in the new key; pivot chords must be diatonic in both keys)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 384 (when one key is minor, the pivot chord may use any note of the ascending or descending melodic minor scale)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. xix, 122 (a pivot harmony is written with its Roman numeral in each key)",
        },
    ],
};

pub const NO_COMMON_CHORD: ReaderRule = ReaderRule {
    id: "modulation.no_common_chord",
    summary: "When the chord before the point of modulation does not belong to both keys, the key change \
              has no diatonic pivot chord. Such a modulation may pass through an altered chord or a \
              single common tone, follow a sequence, or change key directly, as often happens between \
              phrases. These kinds are not told apart here.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 313–314 (altered chords as common chords; sequential modulation)",
        },
        Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 317 (modulation by common tone)" },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 322 (direct modulations occur without common chords, common tones or sequences, most often between phrases)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 462 (a tonal center may shift abruptly, without a pivot chord or common tone)",
        },
    ],
};

pub const CHANGE_OF_MODE: ReaderRule = ReaderRule {
    id: "modulation.change_of_mode",
    summary: "A change between the major and the minor key on the same tonic is a change of mode. The \
              tonic stays, so it is not a modulation and has no pivot chord.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "pp. 298, 300 (when the mode changes the keynote remains the same; movement from a key to its parallel is called a change of mode, not a modulation)",
    }],
};

/// Every judgment about key changes, in the order they are made.
pub const MODULATION_RULES: &[ReaderRule] =
    &[POINT_OF_MODULATION, PIVOT_CHORD, NO_COMMON_CHORD, CHANGE_OF_MODE];
