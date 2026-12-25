//! The rules by which a reading offered is preferred, with their sources. A moving bass note makes no further reading
//! preferred: "we would not consider these notes to be creating inversions at all" (Kostka, Payne and Almén 2023, p. 115). Nor
//! does a seventh that may be a nonchord tone, "as is frequently the case with seventh chords of all types" (p. 247).

use crate::engine::rule::Citation;
use crate::rules::sources::{KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};

/// A reason to prefer a reading offered.
pub struct PreferenceRule {
    pub id: &'static str,
    pub summary: &'static str,
    pub citations: &'static [Citation],
}

pub const RANKED_FIRST: PreferenceRule = PreferenceRule {
    id: "preferred.ranked_first",
    summary: "Prefers the reading that the comparisons rank first, and any that ties with it.",
    citations: &[Citation {
        source: TEMPERLEY_2001,
        locator: "p. 219 (of the analyses held, \"the analysis with the highest score being the preferred one\")",
    }],
};

pub const STRONG_BEAT_CHORD: PreferenceRule = PreferenceRule {
    id: "preferred.strong_beat_chord",
    summary: "Prefers the reading that ranks first at the last strong beat, the start of the bar or of its second half, where it \
              is still offered. It stops where the notes sounding at a later beat state another chord in full: a triad with a \
              note outside the reading's chord.",
    citations: &[Citation {
        source: TEMPERLEY_2001,
        locator: "pp. 150–151 (HPR 2, \"Prefer chord-spans that start on strong beats of the meter\"); p. 221 (whether \
                      something is a chord or \"just an ornamental event\" is \"perhaps the most common source of \
                      uncertainty\": \"the strong beat rule resists changes of harmony on weak beats\")",
    }],
};

pub const MOMENT_CHORD: PreferenceRule = PreferenceRule {
    id: "preferred.moment_chord",
    summary: "Prefers, in the key of a preferred reading, the chord that leaves the fewest notes unexplained over the part of the \
              beat, where that is fewer than the preferred reading leaves. Every note sounding must belong to it, and the \
              notes that identify it must sound together while it lasts.",
    citations: &[Citation {
        source: TEMPERLEY_2001,
        locator: "p. 221 (what speaks for a chord of its own against the chord it may decorate: \"the compatibility rule favors \
                  treating notes as chord-tones rather than ornamental tones\")",
    }],
};

pub const CLOSE_KEY: PreferenceRule = PreferenceRule {
    id: "preferred.close_key",
    summary: "Prefers a reading that names the chord of a preferred reading in another key, where that key makes the passage less \
              likely than the best key by less than a change of key costs (offers.too_costly), and something else speaks \
              for it: it fits the moment's bar or half bar and its neighbors better than the preferred reading's key, or it \
              is the main key, the key the music last closed in, or the major key on the tonic of the minor key that fits best.",
    citations: &[Citation {
        source: TEMPERLEY_2001,
        locator: "p. 188 (\"key has inertia: we prefer to remain in the key we are in, unless there is strong and persistent \
                  evidence to the contrary\"); p. 222 (in a brief move to another key, \"the key-profile rule favors a change \
                  of key, while the modulation rule discourages it\")",
    }],
};

pub const DOMINANT_SEVENTH: PreferenceRule = PreferenceRule {
    id: "preferred.dominant_seventh",
    summary: "Prefers V7 where vii° or its seventh chord is preferred in the same key, if V7 leaves no more notes unexplained. \
              It does not prefer vii° for V7.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "pp. 102–103 (\"vii° and V are so closely related that moving from one to the other is not considered to be a \
                  'progression' at all\"; \"the V is the stronger sound\")",
    }],
};

/// Every rule, in the order in which they are tried: a reading is given the first reason found.
pub const PREFERENCE_RULES: &[&PreferenceRule] =
    &[&RANKED_FIRST, &STRONG_BEAT_CHORD, &MOMENT_CHORD, &CLOSE_KEY, &DOMINANT_SEVENTH];
