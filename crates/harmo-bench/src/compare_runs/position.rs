//! Names a frame by its measure and beat, as `harmo explain` reads a place.

use harmo::score::frames::FRAME;
use harmo::score::model::Measure;

/// Writes the place of a frame as MEASURE.BEAT, beats counted in quarter notes from 1, such as `15.2` or
/// `15.2.5`, or `None` if the frame lies before the first measure.
pub fn place_of(measures: &[Measure], frame: usize) -> Option<String> {
    place_at(measures, frame as f64 * FRAME)
}

/// Writes the place of a time in quarter notes as `place_of` writes a frame's.
pub fn place_at(measures: &[Measure], time: f64) -> Option<String> {
    let measure = measures.iter().rev().find(|measure| measure.start <= time + 1e-6)?;
    let beat = time - measure.start + 1.0;
    Some(format!("{}.{}", measure.number, number_text(beat)))
}

/// Writes a number without trailing zeros, such as `2` or `2.375`.
pub fn number_text(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}
