//! Phrase reading: a reader over the score and the cadences of the key layer's readings that places
//! phrase endings.
//!
//! Like the cadence detector, the reader takes no part in the search. It weighs, at each note of the
//! melody, the cited rules in `rules` (a cadence, a fermata, a gap after the note, and the lengths and
//! metrical placement of the phrases this would make), and finds the best division of the music into
//! phrases left to right. `reader` applies it to the readings held at each moment and to the reading ranked first at the end,
//! and `held` finds the division held after each slice. In the search that holds a listener state, the readings
//! offered end phrases by the conditions of `conditions` instead, which weigh nothing.

pub mod alternatives;
pub mod candidates;
pub mod conditions;
pub mod division;
pub mod findings;
pub mod held;
pub mod listener;
pub mod melody;
pub mod reader;
pub mod repeats;
pub mod rules;
pub mod score;

use serde::Serialize;

/// The furthest, in quarter notes, that the reader hears past a phrase ending before judging it.
pub const LOOK_AHEAD: f64 = 2.0;

/// Which kinds of evidence the reader weighs. Leaving some out measures what each contributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    /// `phrase.cadence`.
    pub cadences: bool,
    /// `phrase.gap`.
    pub gaps: bool,
    /// `phrase.length` and `phrase.parallelism`.
    pub shape: bool,
    /// `phrase.fermata`.
    pub fermatas: bool,
}

impl Evidence {
    pub const ALL: Evidence = Evidence { cadences: true, gaps: true, shape: true, fermatas: true };

    /// The evidence weighed by each row of the phrase measure, each adding to the one before.
    pub const ADDED: [(&'static str, Evidence); 4] = [
        ("cadences", Evidence { cadences: true, gaps: false, shape: false, fermatas: false }),
        ("+ gaps", Evidence { cadences: true, gaps: true, shape: false, fermatas: false }),
        ("+ length, parallelism", Evidence { cadences: true, gaps: true, shape: true, fermatas: false }),
        ("+ fermatas", Evidence::ALL),
    ];
}

/// What one rule found about a phrase ending, and how much it adds to the ending's score.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finding {
    pub rule: &'static str,
    pub found: String,
    pub score: f32,
}

/// A phrase ending: the slice on which the phrase's last note or chord begins, and the rules that placed it.
#[derive(Clone, Debug, PartialEq)]
pub struct PhraseEnding {
    pub slice: usize,
    /// What each rule found about the ending and the phrase it closes.
    pub findings: Vec<Finding>,
    /// Other placements of the ending that score within the interpretive margin, closest first.
    pub alternatives: Vec<Alternative>,
}

/// Another placement of a phrase ending, and how far the division with it falls below the best.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alternative {
    /// The slice of the other ending, or `None` for no ending between the neighboring ones.
    pub slice: Option<usize>,
    pub score_gap: f32,
}
