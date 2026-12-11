//! Loads a piece's cadence labels or phrase endings, placed on the score's timeline.

use crate::groundtruth::load_harmonies;
use crate::manifest::ManifestPiece;
use harmo::readers::cadence::CadenceKind;
use harmo::score::model::{Offset, Score};
use harmo::theory::key::Key;
use std::path::Path;

/// What a piece's labels say about its cadences.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CadenceSource {
    /// Cadences labeled by type, by DCML's annotators.
    Dcml,
    /// Phrase endings, without a cadence type.
    PhraseEnds,
}

/// A labeled cadence or phrase ending.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CadenceLabel {
    pub time: Offset,
    /// The cadence's type, or `None` for a phrase ending.
    pub kind: Option<CadenceKind>,
    /// The key of the chord on which it arrives: the key it tonicizes, if any, or else its key.
    pub key: Option<Key>,
}

/// The cadence labels of a piece, from the first file that carries them:
/// a DCML analysis if the piece has one, or else the main analysis.
pub struct CadenceLabels {
    pub source: CadenceSource,
    pub labels: Vec<CadenceLabel>,
}

/// Loads the piece's cadence labels, or returns `None` when it has none.
pub fn load_cadence_labels(
    root: &Path,
    entry: &ManifestPiece,
    score: &Score,
) -> Result<Option<CadenceLabels>, String> {
    let Some(path) = entry.cadences.get("DCML").or_else(|| entry.cadences.get("main")) else {
        return Ok(None);
    };
    let harmonies = load_harmonies(&root.join(path), score)?;
    let label = |h: &crate::groundtruth::PlacedHarmony| {
        let kind = h.cadence.as_deref().and_then(CadenceKind::parse);
        (kind.is_some() || h.is_phrase_end).then(|| CadenceLabel {
            time: h.time,
            kind,
            key: h.label.map(|l| l.reference_key()),
        })
    };
    let labels = without_repeats(harmonies.iter().filter_map(label).collect());
    let source =
        if labels.iter().any(|l| l.kind.is_some()) { CadenceSource::Dcml } else { CadenceSource::PhraseEnds };
    Ok(Some(CadenceLabels { source, labels }))
}

/// Drops each label that repeats an earlier one at the same time. A label written in both endings of a repeat
/// lands twice on one bar when the score writes that ending only once.
fn without_repeats(labels: Vec<CadenceLabel>) -> Vec<CadenceLabel> {
    let mut kept: Vec<CadenceLabel> = Vec::with_capacity(labels.len());
    for label in labels {
        if !kept.iter().any(|k| k.kind == label.kind && (k.time - label.time).abs() < 1e-6) {
            kept.push(label);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pac(time: Offset) -> CadenceLabel {
        CadenceLabel { time, kind: Some(CadenceKind::Pac), key: None }
    }

    #[test]
    fn a_label_of_both_endings_on_one_bar_counts_once() {
        assert_eq!(without_repeats(vec![pac(4.0), pac(8.0), pac(4.0)]), vec![pac(4.0), pac(8.0)]);
    }

    #[test]
    fn labels_of_another_type_at_the_same_time_stay() {
        let phrase_end = CadenceLabel { time: 4.0, kind: None, key: None };
        assert_eq!(without_repeats(vec![pac(4.0), phrase_end]), vec![pac(4.0), phrase_end]);
    }
}
