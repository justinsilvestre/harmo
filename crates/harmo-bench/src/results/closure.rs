//! The cadences, phrase endings and key changes that the readings offered at the end of the piece contain, against the
//! experts' labels, summed by collection for the pieces we develop on.

use crate::cadence::labels::CadenceSource;
use crate::closure::intervals::SPLITS;
use crate::judging_point::JudgingPoint;
use crate::manifest::NAMED_SUBSETS;
use crate::results::set_names::row_name;
use crate::runner::PieceResult;
use harmo::readers::cadence::CadenceKind;
use serde::{Deserialize, Serialize};

/// The cadence types given, in the order of the table's columns.
pub const CADENCE_TYPES: [CadenceKind; 4] =
    [CadenceKind::Pac, CadenceKind::Iac, CadenceKind::Half, CadenceKind::Deceptive];

/// What was offered of one kind of event, against the experts' labels of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    /// The experts' labels.
    pub labels: f64,
    /// Those that a reading offered contains.
    pub found: f64,
    /// What is offered.
    pub offered: f64,
    /// Of it, what no expert's label accounts for.
    pub unmatched: f64,
}

impl Tally {
    fn add(&mut self, other: &Tally) {
        self.labels += other.labels;
        self.found += other.found;
        self.offered += other.offered;
        self.unmatched += other.unmatched;
    }

    /// The share of the labels found, in percent, or `None` where there are none.
    pub fn found_share(&self) -> Option<f64> {
        (self.labels > 0.0).then_some(100.0 * self.found / self.labels)
    }

    /// The share of what is offered that no label accounts for, in percent, or `None` where nothing is offered.
    pub fn unmatched_share(&self) -> Option<f64> {
        (self.offered > 0.0).then_some(100.0 * self.unmatched / self.offered)
    }
}

/// The figures of one collection: for each cadence type, for phrase endings and for key changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CollectionClosure {
    pub name: String,
    pub pieces: usize,
    pub cadences: [Tally; CADENCE_TYPES.len()],
    pub phrases: Tally,
    pub key_changes: Tally,
    /// How many of the key-change labels would be found by chance alone.
    pub key_changes_by_chance: f64,
}

impl CollectionClosure {
    /// Gives the column of each kind of event, in the order of the table.
    pub fn columns(&self) -> [&Tally; CADENCE_TYPES.len() + 2] {
        let [a, b, c, d] = &self.cadences;
        [a, b, c, d, &self.phrases, &self.key_changes]
    }

    fn add(&mut self, other: &CollectionClosure) {
        self.pieces += other.pieces;
        self.cadences.iter_mut().zip(&other.cadences).for_each(|(t, o)| t.add(o));
        self.phrases.add(&other.phrases);
        self.key_changes.add(&other.key_changes);
        self.key_changes_by_chance += other.key_changes_by_chance;
    }
}

/// Sums the figures of the pieces of each collection of a split (`SPLITS[split]`) with enough pieces, at the end of
/// the piece, in the order of the collections' names. A collection with fewer than `fewest` pieces is left out. A named
/// subset of pieces drawn for convenience is not a collection. Pieces that no label of a kind covers add nothing to that kind's labels or to what
/// is offered of it, except key changes, which every piece's analyses cover.
pub fn collections(results: &[PieceResult], split: usize, fewest: usize) -> Vec<CollectionClosure> {
    let (_, set) = SPLITS[split];
    let prefix = format!("{set}-");
    let mut names: Vec<&String> =
        results.iter().filter(|r| r.sets.iter().any(|s| s == set)).flat_map(|r| &r.sets).collect();
    names.retain(|name| name.starts_with(&prefix) && !NAMED_SUBSETS.iter().any(|(subset, _)| subset == name));
    names.sort();
    names.dedup();
    let mut rows = Vec::new();
    for name in names {
        let pieces = results.iter().filter(|r| r.sets.contains(name) && r.sets.iter().any(|s| s == set));
        let mut row = CollectionClosure { name: row_name(name), ..CollectionClosure::default() };
        for piece in pieces {
            row.add(&of_piece(piece));
        }
        if row.pieces >= fewest {
            rows.push(row);
        }
    }
    rows
}

fn tally(counts: &crate::cadence::offered::OfferedMatches) -> Tally {
    Tally {
        labels: counts.labels as f64,
        found: counts.labels_offered as f64,
        offered: counts.offered as f64,
        unmatched: counts.unexplained as f64,
    }
}

fn of_piece(result: &PieceResult) -> CollectionClosure {
    let judged = result.judged.at(JudgingPoint::End);
    let mut row = CollectionClosure { pieces: 1, ..CollectionClosure::default() };
    let labelled = result.cadences.as_ref().and_then(|c| c.source);
    if let Some(closure) = &judged.closure {
        if labelled == Some(CadenceSource::Dcml) {
            for (cell, kind) in row.cadences.iter_mut().zip(CADENCE_TYPES) {
                *cell = tally(&closure.by_type[kind as usize]);
            }
        }
        row.phrases = closure.phrases.as_ref().map(tally).unwrap_or_default();
    }
    if let Some(changes) = &judged.key_changes {
        // What no expert accounts for: offered, neither matching a change nor heard as a tonicization.
        let unmatched = changes.offered - changes.matched - changes.tonicized;
        row.key_changes = Tally {
            labels: changes.labels as f64,
            found: changes.labels_offered as f64,
            offered: changes.offered as f64,
            unmatched: unmatched as f64,
        };
        row.key_changes_by_chance = changes.by_chance;
    }
    row
}

/// Sums the rows into one.
pub fn pooled(rows: &[CollectionClosure]) -> CollectionClosure {
    let mut total = CollectionClosure::default();
    rows.iter().for_each(|row| total.add(row));
    total
}

impl CollectionClosure {
    /// The cadences and phrase endings together: the labels, those found, what is offered and what matches none.
    pub fn cadences_and_phrases(&self) -> Tally {
        let mut total = self.phrases;
        self.cadences.iter().for_each(|t| total.add(t));
        total
    }
}
