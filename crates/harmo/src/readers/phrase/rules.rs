//! The judgments of the phrase reader, each with its sources.
//!
//! These rules read the key layer's readings and the score after the search and add nothing to any score.

use crate::engine::rule::Citation;
use crate::readers::ReaderRule;
use crate::rules::sources::{CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023, SCHULTZ_ET_AL_2018, TEMPERLEY_2001};

pub const CADENCE: ReaderRule = ReaderRule {
    id: "phrase.cadence",
    summary: "A cadence closes a phrase or a larger unit: a phrase ending is favored where the cadence \
              detector hears a cadence arrive, on the cadence's final chord. A phrase may also end without \
              a cadence, so an ending without one costs nothing by this rule.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 150 (a phrase is a relatively independent musical idea terminated by a cadence)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 17 (cadential closure works at the level of the four-measure phrase and above; the \
                      antecedent, the consequent and the continuation close with a cadence, but the \
                      presentation phrase never does, and note 27: there is no consensus that a phrase must \
                      end with one)",
        },
    ],
};

pub const FERMATA: ReaderRule = ReaderRule {
    id: "phrase.fermata",
    summary: "A fermata marks the end of a phrase in music, such as a chorale, that marks its phrase \
              endings with fermatas: a phrase ending is favored on the chord under it.",
    citations: &[Citation {
        source: SCHULTZ_ET_AL_2018,
        locator: "p. 69 (a phrase of a Bach chorale ends where the voices reach a fermata)",
    }],
};

pub const GAP: ReaderRule = ReaderRule {
    id: "phrase.gap",
    summary: "Phrase endings are favored after long notes and rests in the melody, the first voice of \
              the first part: the gap after a note is the time to the next note's onset plus the rest before it, \
              relative to the mean time between the onsets heard before. A gap larger than usual favors an \
              ending and a smaller one disfavors it. The gap is read no further than two quarter notes past \
              the note's onset.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 68 (PSPR 1, the gap rule: prefer phrase boundaries at large inter-onset and offset-to-onset intervals)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 72 (the gap score sums the two intervals and divides by the mean inter-onset interval of the notes so far)",
        },
    ],
};

pub const LENGTH: ReaderRule = ReaderRule {
    id: "phrase.length",
    summary: "Phrases are favored that are about as long as typical phrases. A phrase is penalized by how \
              many times it is shorter or longer than the typical length, on a logarithmic scale, so that a \
              phrase half or twice as long costs one unit.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 69 (PSPR 2, the phrase length rule: prefer phrases of roughly eight notes)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 72 (the penalty |log2 N − 3| for a phrase of N notes)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 17 (a phrase embraces approximately four bars; a unit closed by a cadence is usually no shorter than four measures)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 153 (cadences occurring regularly every four measures, each marking the end of a phrase)",
        },
    ],
};

pub const PARALLELISM: ReaderRule = ReaderRule {
    id: "phrase.parallelism",
    summary: "Successive phrases are favored that begin at the same point in the bar: a phrase that begins \
              at another distance before the next barline than the phrase before it is penalized.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 70 (PSPR 3, the metrical parallelism rule: prefer to begin successive groups at parallel points in the metrical structure)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 72 (a penalty when the first notes of successive phrases differ in their metrical position)",
        },
    ],
};

pub const PIECE_END: ReaderRule = ReaderRule {
    id: "phrase.piece_end",
    summary: "The last note of the piece ends a phrase.",
    citations: &[Citation {
        source: TEMPERLEY_2001,
        locator: "p. 71 (in a well-formed grouping analysis the last note must be the end of a phrase)",
    }],
};

pub const ALTERNATIVE_ENDING: ReaderRule = ReaderRule {
    id: "phrase.alternative_ending",
    summary: "Phrase endings are read as the best-scoring division of the music into phrases, found left \
              to right. Where moving a phrase ending to another note, or leaving it out, scores within the \
              interpretive margin of the best division, the ending is interpretive and the other placements \
              are given as alternatives.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 72–73 (the best analysis is found left to right, scoring each phrase as it closes)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 151 (there is a good deal of subjectivity in identifying phrases; what is a phrase to one listener may be a subphrase to another)",
        },
    ],
};

pub const LATER_ENDING: ReaderRule = ReaderRule {
    id: "phrase.later_ending",
    summary: "A second or later ending of a repeat closes the phrase that the first ending closed, since in \
              performance it follows the repeated music in place of the first ending. The phrase it ends \
              begins where that phrase began, and its length and its place in the bar are measured as heard, \
              without the first ending. The first ending's own phrase endings are read as they were heard \
              before the later ending began.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 331 (repetition does not usually change the formal analysis: a form is the same whether both, one or no repeats are taken)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 69–70 (PSPR 2 and 3, the phrase length and metrical parallelism rules, judged on the phrases as heard)",
        },
    ],
};

/// The reader's rules, in the order a phrase ending's trace lists them.
pub const PHRASE_RULES: &[ReaderRule] =
    &[CADENCE, FERMATA, GAP, PIECE_END, LENGTH, PARALLELISM, LATER_ENDING, ALTERNATIVE_ENDING];
