//! Loads a piece's labeled phrase endings, placed on the score's timeline.

use crate::groundtruth::load_harmonies;
use crate::manifest::ManifestPiece;
use harmo::score::model::{Offset, Score};
use std::path::Path;

/// Loads the times of the piece's labeled phrase endings, from the file that carries its cadence labels:
/// the fermatas of the chorales and the phrase marks of TAVERN's first analyst, or DCML's phrase endings.
/// Returns `None` when the piece has no such labels.
pub fn load_phrase_ends(
    root: &Path,
    entry: &ManifestPiece,
    score: &Score,
) -> Result<Option<Vec<Offset>>, String> {
    let Some(path) = entry.cadences.get("DCML").or_else(|| entry.cadences.get("main")) else {
        return Ok(None);
    };
    let harmonies = load_harmonies(&root.join(path), score)?;
    let mut times: Vec<Offset> =
        harmonies.iter().filter(|h| h.is_phrase_end || h.is_dcml_phrase_end).map(|h| h.time).collect();
    // An ending marked in both endings of a repeat lands twice on one bar when the score writes the ending once.
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    Ok((!times.is_empty()).then_some(times))
}

/// Loads the times of the phrase endings that a second analyst marks, from the first analysis named under
/// the piece's cadences other than the main and DCML analyses: TAVERN's second analyst.
/// Returns `None` when there is no such analysis or it marks no endings.
pub fn load_second_phrase_ends(
    root: &Path,
    entry: &ManifestPiece,
    score: &Score,
) -> Result<Option<Vec<Offset>>, String> {
    let second = entry.cadences.iter().find(|(analyst, _)| !["main", "DCML"].contains(&analyst.as_str()));
    let Some((_, path)) = second else { return Ok(None) };
    let harmonies = load_harmonies(&root.join(path), score)?;
    let times: Vec<Offset> = harmonies.iter().filter(|h| h.is_phrase_end).map(|h| h.time).collect();
    Ok((!times.is_empty()).then_some(times))
}
