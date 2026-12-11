//! Reads the tempos that a MusicXML file gives its score, which the viewer uses to play it.

use harmo::score::model::{Measure, Offset};
use roxmltree::{Document, Node, ParsingOptions};
use serde::Serialize;
use std::collections::BTreeMap;

/// A tempo and the time from which it applies.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    /// The start of the measure in which the tempo is written, in quarter notes from the start of the piece.
    pub start: Offset,
    pub quarters_per_minute: f64,
}

/// Returns the tempos of a MusicXML file in time order, without repeats of the tempo before.
/// `measures` are the measures of the score read from the same file.
pub fn tempos_of(musicxml: &str, measures: &[Measure]) -> Vec<Tempo> {
    let options = ParsingOptions { allow_dtd: true, ..ParsingOptions::default() };
    let Ok(document) = Document::parse_with_options(musicxml, options) else {
        return vec![];
    };
    let tempo = |(index, quarters_per_minute): (usize, f64)| {
        measures.get(index).map(|measure| Tempo { start: measure.start, quarters_per_minute })
    };
    let mut tempos: Vec<Tempo> = tempos_by_measure(&document).into_iter().filter_map(tempo).collect();
    tempos.dedup_by_key(|tempo| tempo.quarters_per_minute);
    tempos
}

/// Returns the tempo written in each measure that has one, by the measure's index within its part.
/// A sounding tempo takes the place of a metronome mark in the same measure, and a later mark that of
/// an earlier one.
fn tempos_by_measure(document: &Document) -> BTreeMap<usize, f64> {
    let mut sounded = BTreeMap::new();
    let mut marked = BTreeMap::new();
    for part in document.root_element().children().filter(|n| n.has_tag_name("part")) {
        for (index, measure) in part.children().filter(|n| n.has_tag_name("measure")).enumerate() {
            sounded.extend(last_tempo(measure, sound_tempo).map(|tempo| (index, tempo)));
            marked.extend(last_tempo(measure, metronome_tempo).map(|tempo| (index, tempo)));
        }
    }
    marked.extend(sounded);
    marked
}

fn last_tempo(measure: Node, read: fn(Node) -> Option<f64>) -> Option<f64> {
    let is_tempo = |tempo: &f64| tempo.is_finite() && *tempo > 0.0;
    measure.descendants().filter_map(read).filter(is_tempo).fold(None, |_, tempo| Some(tempo))
}

/// Reads `<sound tempo="...">`, which MusicXML defines as quarter notes per minute.
fn sound_tempo(node: Node) -> Option<f64> {
    node.has_tag_name("sound").then(|| node.attribute("tempo")?.trim().parse().ok()).flatten()
}

/// Reads a `<metronome>` that gives a note value and how many of it sound per minute.
fn metronome_tempo(node: Node) -> Option<f64> {
    if !node.has_tag_name("metronome") {
        return None;
    }
    let text_of = |tag: &str| node.children().find(|n| n.has_tag_name(tag)).and_then(|n| n.text());
    let per_minute: f64 = text_of("per-minute")?.trim().parse().ok()?;
    let dots = node.children().filter(|n| n.has_tag_name("beat-unit-dot")).count() as i32;
    let dotted = 2.0 - 0.5f64.powi(dots);
    Some(per_minute * quarters_in(text_of("beat-unit")?.trim())? * dotted)
}

/// Returns the length in quarter notes of a note value as MusicXML names it.
fn quarters_in(note_value: &str) -> Option<f64> {
    let names = ["long", "breve", "whole", "half", "quarter", "eighth", "16th", "32nd", "64th"];
    let index = names.iter().position(|name| *name == note_value)?;
    Some(16.0 / f64::from(1 << index))
}
