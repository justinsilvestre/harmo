//! The readers that work after the search: they read the readings it holds, and the score,
//! and name the cadences, phrase endings, key changes and tonicizations those readings imply, the chords that only decorate
//! another, and the home key that goes on beneath a key visited.
//! Their rules cite their sources like the search's rules, but add nothing to any score.

pub mod beneath;
pub mod cadence;
pub mod key_beneath;
pub mod modulation;
pub mod phrase;
pub mod tonicization;

use crate::engine::rule::Citation;
use serde::Serialize;

/// A judgment of a reader, documented with its sources.
pub struct ReaderRule {
    pub id: &'static str,
    pub summary: &'static str,
    pub citations: &'static [Citation],
}

/// What one reader rule found in deciding one thing, such as a cadence or a pivot chord.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Finding {
    pub rule: &'static str,
    pub found: String,
}

impl Finding {
    pub fn new(rule: &'static str, found: String) -> Finding {
        Finding { rule, found }
    }
}

/// A reader's rules, with the topic they are listed under and what the reader reads.
pub struct Reader {
    pub topic: &'static str,
    pub reads: &'static str,
    pub rules: &'static [ReaderRule],
}

/// Every reader, in the order the rule catalog lists them.
pub const READERS: &[Reader] = &[
    Reader {
        topic: "Cadence",
        reads: "the key layer's readings after the search",
        rules: cadence::rules::CADENCE_RULES,
    },
    Reader {
        topic: "Modulation",
        reads: "the readings after the search",
        rules: modulation::rules::MODULATION_RULES,
    },
    Reader {
        topic: "Tonicization",
        reads: "the readings after the search",
        rules: tonicization::rules::TONICIZATION_RULES,
    },
    Reader {
        topic: "Chord beneath another",
        reads: "the readings ranked first, as they follow one another",
        rules: beneath::rules::BENEATH_RULES,
    },
    Reader {
        topic: "Key beneath another",
        reads: "the readings ranked first, as they follow one another",
        rules: key_beneath::rules::KEY_BENEATH_RULES,
    },
];
