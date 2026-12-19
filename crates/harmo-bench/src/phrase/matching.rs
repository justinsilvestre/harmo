//! Compares phrase endings with labeled ones: the endings the readings place by the conditions of
//! `harmo::readers::phrase::conditions`, and, as a baseline, the arrivals of the detected cadences, each taken as a
//! phrase ending.

use crate::cadence::labels::CadenceLabel;
use crate::cadence::matching::match_pairs;
use crate::closure::counts::{Matches, SecondAnalyst};
use harmo::readers::cadence::Cadence;
use harmo::score::slicing::Slice;

/// The names of the rows of phrase endings that run files record. The conditions weigh no kinds of evidence, so
/// every row holds the same endings; the rows keep the shape of the run files.
pub const ENDING_ROWS: [&str; 4] = ["cadences", "+ gaps", "+ length, parallelism", "+ fermatas"];

/// The rows of the measure: the cadence arrivals, then the rows of `ENDING_ROWS`.
pub const PHRASE_ROWS: usize = 1 + ENDING_ROWS.len();

/// Counts of labeled and detected phrase endings and of the pairs matched between them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PhraseCounts {
    pub labels: u64,
    pub detections: u64,
    pub matched: u64,
}

impl PhraseCounts {
    pub fn merge(&mut self, other: &PhraseCounts) {
        self.labels += other.labels;
        self.detections += other.detections;
        self.matched += other.matched;
    }
}

/// The phrase figures of one piece with labeled phrase endings, for each row of the measure,
/// for the readings held at each moment and for the reading ranked first at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PiecePhrases {
    pub bars: u64,
    pub now: [PhraseCounts; PHRASE_ROWS],
    pub top: [PhraseCounts; PHRASE_ROWS],
}

/// The cadences heard at each moment and those of the reading ranked first at the end, with the phrase endings of each.
pub struct HeardCadences<'a> {
    /// The slices of the phrase endings heard at each moment, for each row of `ENDING_ROWS`.
    pub now_endings: &'a [Vec<usize>],
    /// The slices of the phrase endings of the reading ranked first at the end, for each row of
    /// `ENDING_ROWS`.
    pub top_endings: &'a [Vec<usize>],
    pub now: &'a [Cadence],
    pub top: &'a [Cadence],
}

/// Places the phrase endings of a piece in each way the measure compares, and counts them against the labels.
pub fn piece_phrases(slices: &[Slice], labels: &[f64], cadences: &HeardCadences, bars: u64) -> PiecePhrases {
    let count = |found: Vec<usize>| {
        let times: Vec<f64> = found.iter().map(|&slice| slices[slice].start).collect();
        count_phrases(labels, &times)
    };
    let arrivals = |cadences: &[Cadence]| cadences.iter().map(|c| c.slice).collect();
    let mut phrases = PiecePhrases { bars, ..PiecePhrases::default() };
    phrases.now[0] = count(arrivals(cadences.now));
    phrases.top[0] = count(arrivals(cadences.top));
    for row in 0..ENDING_ROWS.len() {
        phrases.now[row + 1] = count(cadences.now_endings[row].clone());
        phrases.top[row + 1] = count(cadences.top_endings[row].clone());
    }
    phrases
}

/// Compares a second analyst's phrase endings with the first's, and the endings of the last row of `ENDING_ROWS`
/// with the second analyst's.
pub fn second_analyst(
    slices: &[Slice],
    (first, second): (&[f64], &[f64]),
    cadences: &HeardCadences,
) -> SecondAnalyst {
    let all = ENDING_ROWS.len() - 1;
    let now = &cadences.now_endings[all];
    let matches = |found: &[usize]| {
        let times: Vec<f64> = found.iter().map(|&slice| slices[slice].start).collect();
        Matches::of(&count_phrases(second, &times))
    };
    SecondAnalyst {
        analysts: Matches::of(&count_phrases(first, second)),
        now: matches(now),
        top: matches(&cadences.top_endings[all]),
    }
}

/// Counts detected phrase endings against labeled ones, paired one to one within the cadence tolerance.
pub fn count_phrases(labels: &[f64], detected: &[f64]) -> PhraseCounts {
    let labeled: Vec<CadenceLabel> =
        labels.iter().map(|&time| CadenceLabel { time, kind: None, key: None }).collect();
    PhraseCounts {
        labels: labels.len() as u64,
        detections: detected.len() as u64,
        matched: match_pairs(&labeled, detected).len() as u64,
    }
}
