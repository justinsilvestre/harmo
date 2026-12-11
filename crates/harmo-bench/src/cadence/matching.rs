//! Compares detected cadences with labeled ones: which labels each detection matches,
//! and the counts from which precision, recall, confusion between types and key agreement follow.

use crate::cadence::labels::{CadenceLabel, CadenceLabels, CadenceSource};
use crate::cadence::offered::OfferedClosure;
use harmo::readers::cadence::{Cadence, CadenceKind};
use harmo::score::slicing::Slice;

/// How far, in quarter notes, a detected cadence may arrive from a labeled one and still match it.
/// No source gives a value: a quarter note allows for a final chord that the engine hears
/// beginning a beat early or late, as over a cadential six-four.
pub const CADENCE_TOLERANCE: f64 = 1.0;

const KINDS: usize = CadenceKind::ALL.len();

/// Counts of labeled and detected cadences and of the pairs matched between them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CadenceCounts {
    /// Labeled cadences, by type.
    pub labels: [u64; KINDS],
    pub phrase_ends: u64,
    /// Detected cadences, by type.
    pub detections: [u64; KINDS],
    /// Matched pairs, by the label's type (rows) and the detection's type (columns).
    pub confusion: [[u64; KINDS]; KINDS],
    /// Phrase endings that a detection matches, by the detection's type.
    pub phrase_ends_found: [u64; KINDS],
    /// Matched cadences whose label gives a key, and those of them whose detected key is the label's.
    pub keyed_pairs: u64,
    pub key_agreements: u64,
}

/// The cadence figures of one piece: for the readings offered at each moment, for the readings ranked first at
/// each moment and for the reading ranked first at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PieceCadences {
    pub bars: u64,
    /// What the piece's labels say about its cadences, if it has any.
    pub source: Option<CadenceSource>,
    pub now: CadenceCounts,
    pub top: CadenceCounts,
    /// The cadences and phrase endings that the readings offered at each moment hear, two bars on.
    pub offered: OfferedClosure,
}

impl CadenceCounts {
    pub fn merge(&mut self, other: &CadenceCounts) {
        for kind in 0..KINDS {
            self.labels[kind] += other.labels[kind];
            self.detections[kind] += other.detections[kind];
            self.phrase_ends_found[kind] += other.phrase_ends_found[kind];
            for detected in 0..KINDS {
                self.confusion[kind][detected] += other.confusion[kind][detected];
            }
        }
        self.phrase_ends += other.phrase_ends;
        self.keyed_pairs += other.keyed_pairs;
        self.key_agreements += other.key_agreements;
    }

    /// Detections that match no label.
    pub fn unmatched_detections(&self) -> u64 {
        let matched: u64 =
            self.confusion.iter().flatten().sum::<u64>() + self.phrase_ends_found.iter().sum::<u64>();
        self.detections.iter().sum::<u64>() - matched
    }
}

/// Counts the detections of one reading against a piece's labels.
pub fn count_cadences(
    labels: Option<&CadenceLabels>,
    detections: &[Cadence],
    slices: &[Slice],
) -> CadenceCounts {
    let mut counts = CadenceCounts::default();
    for detection in detections {
        counts.detections[detection.kind as usize] += 1;
    }
    let Some(labels) = labels else { return counts };
    let times: Vec<f64> = detections.iter().map(|d| slices[d.slice].start).collect();
    for (label, detection) in match_pairs(&labels.labels, &times) {
        add_pair(&mut counts, &labels.labels[label], &detections[detection]);
    }
    for label in &labels.labels {
        match label.kind {
            Some(kind) => counts.labels[kind as usize] += 1,
            None => counts.phrase_ends += 1,
        }
    }
    debug_assert!(labels.source == CadenceSource::PhraseEnds || counts.phrase_ends == 0);
    counts
}

fn add_pair(counts: &mut CadenceCounts, label: &CadenceLabel, detection: &Cadence) {
    match label.kind {
        Some(kind) => counts.confusion[kind as usize][detection.kind as usize] += 1,
        None => counts.phrase_ends_found[detection.kind as usize] += 1,
    }
    if let Some(key) = label.key {
        counts.keyed_pairs += 1;
        counts.key_agreements += u64::from(key == detection.key);
    }
}

/// Pairs labels with detections one to one, the closest in time first,
/// within `CADENCE_TOLERANCE`. Returns (label index, detection index) pairs.
pub fn match_pairs(labels: &[CadenceLabel], times: &[f64]) -> Vec<(usize, usize)> {
    let mut candidates: Vec<(f64, usize, usize)> = Vec::new();
    for (i, label) in labels.iter().enumerate() {
        for (j, time) in times.iter().enumerate() {
            let distance = (label.time - time).abs();
            if distance <= CADENCE_TOLERANCE + 1e-6 {
                candidates.push((distance, i, j));
            }
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut used_labels, mut used_times) = (vec![false; labels.len()], vec![false; times.len()]);
    let mut pairs = Vec::new();
    for (_, i, j) in candidates {
        if !used_labels[i] && !used_times[j] {
            (used_labels[i], used_times[j]) = (true, true);
            pairs.push((i, j));
        }
    }
    pairs
}
