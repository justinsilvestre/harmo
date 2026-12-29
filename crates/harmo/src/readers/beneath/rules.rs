//! The judgments that find a chord which only decorates another, each with its sources.

use crate::engine::rule::Citation;
use crate::readers::ReaderRule;
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023,
};

pub const BETWEEN_STATEMENTS: ReaderRule = ReaderRule {
    id: "beneath.between_statements",
    summary: "A chord between two statements of one chord decorates that chord, which goes on beneath it, where its bass stays \
              or moves by step: from the chord before and to the chord after, or on one side where the chord comes back over \
              another of its notes. The two statements may differ in bass and seventh, and the dominant and the \
              leading-tone chord count as one.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "pp. 137, 139 (V6 as a neighboring chord and vii°6 as a passing chord within the tonic)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 156 (an incomplete-neighbor chord, whose bass is reached by leap and goes on by step)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 172 (a chord that looks like I6 between ii6 and ii is neither the beginning nor the goal of a motion, but stands on a passing tone while ii goes on)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 333 (V does not move to IV6, but moves through IV6 to V6)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 137, 139–140 (the passing and the pedal six-four, whose numerals stand in parentheses for their weak harmonic function)",
        },
    ],
};

pub const OWN_WORK: ReaderRule = ReaderRule {
    id: "beneath.own_work",
    summary: "A chord with work of its own decorates nothing: a dominant in root position; an applied chord that goes to its \
              goal, the goal itself, and an augmented sixth that goes to the dominant; a chord at which a phrase or cadence \
              ends, unless the chord around it was the goal already; and a chord both longer and on a stronger beat than the one before it. \
              Only an inverted dominant between two tonics yields however strong it is, since it needs the tonic.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 98–99 (inverted dominants prolong the tonic, and the dominant that matters is the one in root position at the end)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 157 (where the dominant has been the goal already, the tonics after it neither begin nor end a progression)",
        },
    ],
};

pub const TONIC_IN_DOMINANT: ReaderRule = ReaderRule {
    id: "beneath.tonic_in_dominant",
    summary: "A tonic between two dominants decorates the dominant where it stands on a weaker beat than one of them and is no \
              longer than the first, and where it doesn't resolve the first: the first is a plain triad, or the tonic is a \
              six-four. A dominant with a seventh, or a leading-tone chord, needs the tonic it goes to. Inside an applied \
              chord, too, only a six-four decorates.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 157 (tonics that alternate with a dominant already reached extend and intensify the dominant)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 291 (I passes between V6 and V43, inside the dominant)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "pp. 617–619 (passing six-fours inside a prolonged vii°7/V)",
        },
    ],
};

pub const ROW_OF_SIXTH_CHORDS: ReaderRule = ReaderRule {
    id: "beneath.row_of_sixth_chords",
    summary: "Three or more sixth chords in a row whose bass moves by step decorate the chord that stands on both sides of \
              them.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "pp. 118–120 (parallel sixth chords do not function in the usual fashion, but serve as passing chords that connect the chord at the beginning of the passage to the one at its end)",
    }],
};

pub const SIX_FOUR_DELAYS: ReaderRule = ReaderRule {
    id: "beneath.six_four_delays",
    summary: "A tonic six-four that goes to a dominant in root position over the same bass decorates that dominant, and so does \
              a single chord that comes between the two and leaves the bass by step.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 181 (the cadential six-four does not act as an inversion of I; it decorates the dominant to which it moves)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 353 (a neighboring chord often separates the six-four from its resolution)",
        },
    ],
};

pub const FIFTH_TO_SIXTH: ReaderRule = ReaderRule {
    id: "beneath.fifth_to_sixth",
    summary: "A sixth chord over the root of the chord before decorates that chord, whose fifth only moves up to a sixth, \
              unless it goes on to another bass of its own, or its root falls a fifth to the next chord, as that of a chord with \
              work of its own does.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 173 (the 5-6 technique: IV becomes ii6 as its fifth moves to a sixth)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "pp. 334–335 (an apparent vi6 over the tonic results from a neighboring motion)",
        },
    ],
};

/// The reader's rules, in the order the rule catalog lists them.
pub const BENEATH_RULES: &[ReaderRule] =
    &[BETWEEN_STATEMENTS, OWN_WORK, TONIC_IN_DOMINANT, ROW_OF_SIXTH_CHORDS, SIX_FOUR_DELAYS, FIFTH_TO_SIXTH];
