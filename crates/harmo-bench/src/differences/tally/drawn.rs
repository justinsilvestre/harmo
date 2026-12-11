//! A draw of the spans of one kind, so that a sample of them can be read with `harmo explain`.

use serde::Serialize;
use std::hash::{DefaultHasher, Hash, Hasher};

/// How many places the draw of each kind keeps.
pub const DRAWN_LIMIT: usize = 24;

/// A span drawn from those of one kind, placed as `harmo explain` reads a place.
#[derive(Clone, Debug, Serialize)]
pub struct DrawnPlace {
    pub piece: String,
    /// The span's first frame as MEASURE.BEAT, beats counted in quarter notes from 1.
    pub at: String,
    pub frames: u64,
    pub expert: String,
    pub engine: String,
    /// The span's key in the draw: the places with the smallest keys are kept.
    #[serde(skip)]
    pub key: f64,
}

/// Returns a span's key in the draw, which depends only on the piece and the span's first frame.
/// Keeping the smallest keys draws each span with a chance in proportion to its frames.
pub fn draw_key(piece: &str, first: usize, frames: u64) -> f64 {
    let mut hasher = DefaultHasher::new();
    (piece, first).hash(&mut hasher);
    let uniform = (hasher.finish() >> 11) as f64 / (1u64 << 53) as f64;
    // An exponential variable with rate `frames`: the smallest of these keys is a weighted draw
    // without replacement (Efraimidis and Spirakis 2006).
    -(1.0 - uniform).ln() / frames.max(1) as f64
}

/// Adds places to a draw, keeping only those with the smallest keys.
pub fn keep_drawn(places: &mut Vec<DrawnPlace>, more: &[DrawnPlace]) {
    places.extend_from_slice(more);
    places.sort_by(|a, b| a.key.total_cmp(&b.key));
    places.truncate(DRAWN_LIMIT);
}
