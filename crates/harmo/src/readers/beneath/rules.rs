//! The judgments that find a chord which decorates another, each with its sources.

use crate::engine::rule::Citation;
use crate::readers::ReaderRule;
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, BURSTEIN_STRAUS_2016, CAPLIN_1998, CAPLIN_2024,
    KOSTKA_PAYNE_ALMEN_2023, LERDAHL_JACKENDOFF_1983,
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
    summary: "A chord with work of its own doesn't only decorate: a dominant in root position; an applied chord that goes to a \
              goal other than the main chord, and an augmented sixth that goes to the dominant; a chord on the second or fourth \
              degree that prepares a dominant in root position, and the dominant that such a chord prepares; a chord at which a \
              phrase or cadence ends, unless the chord around it was the goal already; and a chord both longer and on a stronger \
              beat than the one before it, unless it is a six-four or a seventh chord over its seventh whose bass is only the \
              note that the main chord holds. An inverted dominant between two statements of its goal decorates it, but where \
              its bass is reached or left by leap, or it stands on a stronger beat than the first statement, it can as well be \
              heard to go there by work of its own. A chord whose triad belongs whole to the main chord, as where one chord is \
              named in two keys, isn't another chord.",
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
    summary: "A tonic between two dominants decorates the dominant only where it doesn't resolve it: as a six-four on a weaker \
              beat than one of the dominants and no longer than the first, or, in another position, between a plain triad on \
              the dominant and the dominant again, both on stronger beats. A dominant with a seventh, or a leading-tone chord, needs the tonic it \
              goes to. The triad on the sixth degree that takes the place of the tonic after a dominant is judged in the same \
              way. Inside an applied chord, too, only a six-four decorates.",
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
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 148 (V7–VI inside a passage whose goal is the V makes no cadence)",
        },
    ],
};

pub const HELD_BASS: ReaderRule = ReaderRule {
    id: "beneath.held_bass",
    summary: "Several chords of one key over the held root of the chord that stands on both sides of them decorate that chord.",
    citations: &[Citation {
        source: ALDWELL_SCHACHTER_CADWALLADER_2019,
        locator: "p. 407 (a pedal point prolongs a chord, since its bass persists through the transient, subordinate chords above it, and it most often begins and ends with a statement of the chord it prolongs)",
    }],
};

pub const ROW_OF_SIXTH_CHORDS: ReaderRule = ReaderRule {
    id: "beneath.row_of_sixth_chords",
    summary: "Three or more sixth chords of one key in a row, whose bass moves by step in one direction, decorate the chord \
              that stands on both sides of them, unless the first resolves it.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "pp. 118–120 (parallel sixth chords do not function in the usual fashion, but serve as passing chords that connect the chord at the beginning of the passage to the one at its end)",
    }],
};

pub const SIX_FOUR_DELAYS: ReaderRule = ReaderRule {
    id: "beneath.six_four_delays",
    summary: "A tonic six-four that goes to a dominant in root position over the same bass decorates that dominant, and so does \
              a single chord that comes between the two, leaves the bass by step, and doesn't stand on a stronger beat than \
              the six-four, which would then delay nothing. A six-four through which the bass steps in one direction only \
              passes.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 181 (the cadential six-four does not act as an inversion of I; it decorates the dominant to which it moves)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 353 (a neighboring chord often separates the six-four from its resolution)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 144 (the cadential six-four stands in a metrically stronger position than the V that it delays)",
        },
    ],
};

pub const FIFTH_TO_SIXTH: ReaderRule = ReaderRule {
    id: "beneath.fifth_to_sixth",
    summary: "A sixth chord over the root of the chord before decorates that chord, whose fifth only moves up to a sixth. It \
              has work of its own where it goes on to another bass or another form of its own, where its root falls a fifth to \
              the next chord or to the dominant that a tonic six-four delays, where it is the chord on the fourth or the \
              lowered second degree and goes to a dominant, where it is an augmented sixth that goes to one, and where it is the tonic.",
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

pub const TONIC_UNTIL_CLOSE: ReaderRule = ReaderRule {
    id: "beneath.tonic_until_close",
    summary: "A tonic goes on beneath the chords after it, whatever their number, names and weight, until it comes back in the \
              same key, unless the music closes before or as it does. It closes before where a phrase or cadence ends on a chord \
              between (after a tonic that had ended one, only a half cadence counts), or where the dominant is reached, root to \
              root, from its own dominant. It closes on the returning tonic, in root position after a dominant in root position, \
              where a phrase or cadence ends there or a chord prepared that dominant as at a cadence. The chords between \
              have work of their own at their own level. A tonic over its fifth states no tonic, nor does one that only follows \
              such a six-four on no stronger beat. Where a dominant in root position alternates with tonics, on a stronger beat \
              than those on both sides of it and no shorter, the dominant is the main chord instead.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 175 (I–vii°6–I6 is a progression from tonic through dominant to tonic, and within a broader expansion of I it serves the voice leading)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 177 (IV, ii or ii6 and a V that makes no cadence extend the initial tonic, as a subordinate progression within the larger one)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 156 (V or V7 in root position normally precedes the I at an authentic cadence; a bass that steps to I from V6, V65, V43 or vii°6 makes a much weaker articulation)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 23–24 (a dominant that is inverted makes the progression prolongational, not cadential; I–V–I with V in root position is likely cadential at the end of a thematic unit, and prolongational at its beginning; a chord that prepares the dominant typically belongs to a cadential progression)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 187 (a half cadential progression ends on a dominant triad in root position)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 248 (V sounds much more like a goal after a chord applied to it than after IV6)",
        },
        Citation {
            source: CAPLIN_1998,
            locator: "p. 25 (prolongation has two levels: a local one that contains the prolonged and the subordinate chords, and a deeper one that contains the prolonged chord alone)",
        },
        Citation {
            source: LERDAHL_JACKENDOFF_1983,
            locator: "p. 160 (as the head of a span of time, prefer a choice in a relatively strong metrical position)",
        },
    ],
};

pub const WITHIN_PREDOMINANT: ReaderRule = ReaderRule {
    id: "beneath.within_predominant",
    summary: "One chord between two statements of the chord on the fourth or the second degree lies within that chord where it \
              stands on a weaker beat, lasts no longer, and is reached and left with the bass staying or moving by step. This \
              holds for a dominant in root position, too, which goes to no tonic there.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 290 (a V in root position that passes from IV to IV6)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 172 (a passing I6 between ii and ii6, usually in a relatively weak rhythmic position)",
        },
    ],
};

pub const WITHIN_DOMINANT: ReaderRule = ReaderRule {
    id: "beneath.within_dominant",
    summary: "One chord that prepares the dominant (ii, IV, an augmented sixth or a chord applied to the dominant) lies within the \
              dominant where it stands between two dominants of one key and lasts no longer than the first. It doesn't where it \
              leads from an inverted dominant to one in root position, which is the first that can make a cadence.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 286 (a ii between V and V7 doesn't lead to V, which has come already, but results from motion within the expanded V)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 234 (IV6 between V and V6 or V65, within an expanded dominant)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 418 (an augmented sixth chord between two V chords embellishes V)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 389 (the augmented sixth as a neighbor chord to V)",
        },
    ],
};

/// The reader's rules, in the order the rule catalog lists them.
pub const BENEATH_RULES: &[ReaderRule] = &[
    BETWEEN_STATEMENTS,
    OWN_WORK,
    TONIC_IN_DOMINANT,
    HELD_BASS,
    ROW_OF_SIXTH_CHORDS,
    SIX_FOUR_DELAYS,
    FIFTH_TO_SIXTH,
    TONIC_UNTIL_CLOSE,
    WITHIN_PREDOMINANT,
    WITHIN_DOMINANT,
];
