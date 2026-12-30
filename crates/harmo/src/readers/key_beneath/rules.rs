//! The judgments that find a home key going on beneath a key visited, each with its sources.

use crate::engine::rule::Citation;
use crate::readers::ReaderRule;
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023,
};

pub const HOME_COMES_BACK: ReaderRule = ReaderRule {
    id: "key_beneath.home_comes_back",
    summary: "Where the home key comes back after one or more stretches in the keys of its own degrees, scale or borrowed, it \
              is heard to have gone on beneath them, and each of them elaborates a degree of it. The chords can be named from \
              the key visited and from home alike.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 246 (key areas function as offshoots of the main key)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 252 (after a brief stay elsewhere the listener still feels the pull of the main tonic, which can simply come in again)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 386 (an extended tonicization has several chords that lead to a goal chord and are labeled in relation to it)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 289–290 (iii and ii, each elaborated by a ii–V–i of its own within one key)",
        },
    ],
};

pub const OWN_DOMINANT: ReaderRule = ReaderRule {
    id: "key_beneath.own_dominant",
    summary: "The music visits a key only where a V or vii° of that key points to it, in the stretch or just before it: one \
              that is no chord of the home key, or that goes to the tonic triad of the key visited.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 248 (no temporary tonic can long function as such without its own dominant, which often comes before it)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 258 (V/IV sounds like I, so its seventh is needed to make the function clear; V/III and V7/III are usable although they are chords of the minor key)",
        },
    ],
};

pub const ANOTHER_KEY_SETTLES: ReaderRule = ReaderRule {
    id: "key_beneath.another_key_settles",
    summary: "A key takes the place of the home key once a root-position V or V7 has gone to its root-position tonic triad and \
              the music goes on in it to a chord on another root, other than the tonic triad of the home key. What follows is heard from there, and the key before no \
              longer goes on beneath it.",
    citations: &[
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 374 (a modulation is confirmed with a cadence; there is no strict dividing line)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 256, 315 (a passage that goes on in the new key is a modulation; one that returns to the first key immediately might more properly be called a tonicization)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 588, 591 (a modulation is confirmed by cadential function, a tonicized region is not)",
        },
    ],
};

pub const OPENS_AWAY_FROM_HOME: ReaderRule = ReaderRule {
    id: "key_beneath.opens_away_from_home",
    summary: "Where the music doesn't open on the tonic of its first key, the first key to be settled is home, \
              and the stretches before it, if they are in the keys of its degrees, are heard anew within it. A key on whose tonic triad the music opens is not said to be visited within \
              another, since it may be home itself.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 468 (once the key shows, the opening chord is reinterpreted in it)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 7 (with few exceptions a tonal work starts with the tonic of the home key)",
        },
    ],
};

pub const MAIN_KEY_CLOSES: ReaderRule = ReaderRule {
    id: "key_beneath.main_key_closes",
    summary: "The key on whose tonic triad the music opens is the main key once a root-position V or V7 and tonic close it, even \
              where that first chord was read in another key and even where other keys settled first. The stretches since it \
              last closed are then heard within it, each as a degree of it, whatever key came right before. A first chord that \
              is a dominant and goes to the tonic of its key is no opening tonic, nor is an inverted triad read as another degree.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 7 (with few exceptions a tonal work starts with the tonic of the home key)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 119 (the opening tonic establishes the tonality and is the point of departure)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 387 (each key to which the music modulates is labeled by its relation to the main key, even if another key comes right before it)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 246 (even firmly established key areas function as offshoots of the main key)",
        },
    ],
};

/// The reader's rules, in the order the rule catalog lists them.
pub const KEY_BENEATH_RULES: &[ReaderRule] =
    &[HOME_COMES_BACK, OWN_DOMINANT, ANOTHER_KEY_SETTLES, OPENS_AWAY_FROM_HOME, MAIN_KEY_CLOSES];
