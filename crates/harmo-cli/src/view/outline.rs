//! The measure layout and title of a score, which the viewer uses to name places ("m. 14, beat 3"),
//! and its notes and tempos, which the viewer uses to play it.

use super::tempo::Tempo;
use harmo::score::meter::beat_length;
use harmo::score::model::{Measure, Offset, Score};
use roxmltree::{Document, ParsingOptions};
use serde::Serialize;

const EPSILON: f64 = 1e-6;

#[derive(Serialize, Debug, PartialEq)]
pub struct ScoreOutline {
    pub title: String,
    pub measures: Vec<OutlineMeasure>,
    /// Each sounding note's onset and duration, in quarter notes from the start of the piece,
    /// and its MIDI pitch, in order of onset and then of pitch.
    pub notes: Vec<(Offset, Offset, i32)>,
    /// The tempos the score gives, in time order. Empty when it gives none.
    pub tempos: Vec<Tempo>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct OutlineMeasure {
    /// The measure number as written in the score.
    pub number: String,
    pub start: Offset,
    pub duration: Offset,
    /// The length of a beat in quarter notes.
    pub beat_length: Offset,
    /// The beat on which the measure starts: 1, or later for a pickup measure.
    pub first_beat: f64,
}

pub fn outline(score: &Score, title: String, tempos: Vec<Tempo>) -> ScoreOutline {
    let measures = score.measures.iter().enumerate().map(|(i, m)| outline_measure(&score.measures, i, m));
    ScoreOutline { title, measures: measures.collect(), notes: outline_notes(score), tempos }
}

fn outline_notes(score: &Score) -> Vec<(Offset, Offset, i32)> {
    let mut notes: Vec<_> = score.notes.iter().map(|note| (note.onset, note.duration, note.midi)).collect();
    notes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    notes
}

fn outline_measure(measures: &[Measure], index: usize, measure: &Measure) -> OutlineMeasure {
    let beat_length = beat_length(measure);
    let first_beat = if is_pickup(measures, index) { 1.0 + shortfall(measure) / beat_length } else { 1.0 };
    OutlineMeasure {
        number: measure.number.clone(),
        start: measure.start,
        duration: measure.duration,
        beat_length,
        first_beat,
    }
}

/// How far a measure falls short of the length its time signature gives.
fn shortfall(measure: &Measure) -> Offset {
    (measure.nominal_duration() - measure.duration).max(0.0)
}

/// Reports whether a short measure lacks its beginning: the first measure of the piece,
/// or one that completes the short measure before it, as after a repeat sign within a bar.
fn is_pickup(measures: &[Measure], index: usize) -> bool {
    let measure = &measures[index];
    if shortfall(measure) < EPSILON {
        return false;
    }
    match index.checked_sub(1).map(|previous| &measures[previous]) {
        None => true,
        Some(previous) => (shortfall(previous) - measure.duration).abs() < EPSILON,
    }
}

/// Returns the title that a MusicXML file gives its score: the composer, the work and the movement,
/// as far as the file names them.
pub fn title_of(musicxml: &str) -> Option<String> {
    let options = ParsingOptions { allow_dtd: true, ..ParsingOptions::default() };
    let document = Document::parse_with_options(musicxml, options).ok()?;
    let text_of = |tag: &str| -> Option<String> {
        let node = document.descendants().find(|n| n.has_tag_name(tag) && is_named(n.text()))?;
        Some(node.text()?.trim().trim_end_matches(':').to_string())
    };
    let composer = document
        .descendants()
        .find(|n| n.has_tag_name("creator") && n.attribute("type") == Some("composer") && is_named(n.text()))
        .and_then(|n| n.text().map(|t| t.trim().to_string()));
    let mut parts: Vec<String> =
        [composer, text_of("work-title"), text_of("movement-title")].into_iter().flatten().collect();
    parts.dedup();
    if parts.is_empty() { None } else { Some(parts.join(", ")) }
}

fn is_named(text: Option<&str>) -> bool {
    text.is_some_and(|t| !t.trim().is_empty())
}
