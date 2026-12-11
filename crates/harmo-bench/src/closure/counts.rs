//! The counts of one piece behind the precision and recall of its cadences and phrase endings, kept in each
//! run so that the figures can be given with intervals from resampling pieces, and compared between runs.

use crate::cadence::matching::{CadenceCounts, PieceCadences};
use crate::cadence::offered::OfferedClosure;
use crate::phrase::matching::{PHRASE_ROWS, PhraseCounts, PiecePhrases};
use harmo::readers::cadence::CadenceKind;
use serde::{Deserialize, Serialize};

const KINDS: usize = CadenceKind::ALL.len();

/// Labels, detections and the pairs matched between them, of one kind of cadence or of phrase endings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Matches {
    pub labels: u64,
    pub detections: u64,
    pub matched: u64,
}

impl Matches {
    pub fn of(counts: &PhraseCounts) -> Matches {
        Matches { labels: counts.labels, detections: counts.detections, matched: counts.matched }
    }
}

/// The cadences of one reading of a piece against its labels: by type, and of any type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadingCadences {
    /// For each type, its labels, its detections and the detections of that type matching a label of that type.
    pub by_type: [Matches; KINDS],
    /// All labels and detections, matched whatever their types, phrase endings included.
    pub any: Matches,
}

impl ReadingCadences {
    pub fn of(counts: &CadenceCounts) -> ReadingCadences {
        let by_type = std::array::from_fn(|k| Matches {
            labels: counts.labels[k],
            detections: counts.detections[k],
            matched: counts.confusion[k][k],
        });
        let matched =
            counts.confusion.iter().flatten().sum::<u64>() + counts.phrase_ends_found.iter().sum::<u64>();
        let any = Matches {
            labels: counts.labels.iter().sum::<u64>() + counts.phrase_ends,
            detections: counts.detections.iter().sum(),
            matched,
        };
        ReadingCadences { by_type, any }
    }
}

/// The phrase endings of one reading of a piece against its labels: those the reader places without
/// fermatas, and with all its evidence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadingPhrases {
    pub without_fermatas: Matches,
    pub reader: Matches,
}

/// Where a second analyst also marks phrase endings: how the two analysts' marks match each other, and how
/// the reader's endings match the second analyst's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SecondAnalyst {
    /// The first analyst's marks as labels and the second's as detections.
    pub analysts: Matches,
    /// The second analyst's marks as labels and the reader's endings, held at the moment, as detections.
    pub now: Matches,
    /// The same for the reading ranked first at the end.
    pub top: Matches,
}

/// The counts of one piece behind its cadence and phrase figures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PieceClosure {
    pub cadences_now: ReadingCadences,
    pub cadences_top: ReadingCadences,
    /// Absent where the piece has no labeled phrase endings.
    pub phrases_now: Option<ReadingPhrases>,
    pub phrases_top: Option<ReadingPhrases>,
    pub second: Option<SecondAnalyst>,
    /// The cadences and phrase endings that the readings offered at each moment hear, two bars on.
    /// Runs saved before they were measured lack them.
    #[serde(default)]
    pub offered: Option<OfferedClosure>,
}

impl PieceClosure {
    pub fn of(
        cadences: &PieceCadences,
        phrases: Option<&PiecePhrases>,
        second: Option<SecondAnalyst>,
    ) -> Self {
        let reading = |rows: &[PhraseCounts; PHRASE_ROWS]| ReadingPhrases {
            without_fermatas: Matches::of(&rows[PHRASE_ROWS - 2]),
            reader: Matches::of(&rows[PHRASE_ROWS - 1]),
        };
        PieceClosure {
            cadences_now: ReadingCadences::of(&cadences.now),
            cadences_top: ReadingCadences::of(&cadences.top),
            phrases_now: phrases.map(|p| reading(&p.now)),
            phrases_top: phrases.map(|p| reading(&p.top)),
            second,
            offered: Some(cadences.offered),
        }
    }
}

/// Precision, recall and F1, in percent, from summed counts: NaN where a share has nothing to divide.
pub fn rates(labels: f64, detections: f64, matched: f64) -> [f64; 3] {
    let share = |part: f64, whole: f64| if whole == 0.0 { f64::NAN } else { 100.0 * part / whole };
    [share(matched, detections), share(matched, labels), share(2.0 * matched, labels + detections)]
}
