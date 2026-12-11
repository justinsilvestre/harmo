//! Finds runs of labels whose inversion the bass contradicts.
//!
//! A label's figures name its bass, as V6 names the third of V.
//! A label is listed when that bass is never the lowest note while the label is in force,
//! neither over all parts nor in the bottom part (a quartet's cello), while another tone of the chord is.
//! Moving a label in time or reading it in another key cannot find such an error,
//! since an inversion has the same pitches.
//!
//! Two kinds of label are left out as matters of convention or doubt.
//! Over a held pedal, Kostka, Payne and Almén (2023, p. 210) leave the inversions of the chords
//! above it unmarked, and analysts often name the inversion the upper parts make, so a label is left out
//! when one pitch class is lowest throughout it and stays lowest through another label,
//! apart from rests or other notes of up to an eighth note, as when a pedal is restruck.
//! A label whose chord the notes barely state, or that sounds as a single line, leaves its bass to inference.

use super::bass_line::LowestLine;
use super::piece::{LabelSpan, PieceFit};
use harmo::pitch::{Tpc, pitch_class, tpc_name};
use serde::Serialize;

/// One label whose figured bass never sounds lowest.
#[derive(Clone, Debug, Serialize)]
pub struct MisplacedBass {
    pub measure: String,
    pub figure: String,
    /// The bass the figures name.
    pub bass: String,
    /// The lowest note where the label begins, and every chord tone that sounds lowest in its span.
    pub onset_lowest: Option<String>,
    pub lowest_chord_tones: Vec<String>,
    pub frames: f64,
}

/// Consecutive labels whose figured bass never sounds lowest.
#[derive(Clone, Debug, Serialize)]
pub struct InversionRun {
    pub piece: String,
    pub analyst: String,
    pub first_measure: String,
    pub last_measure: String,
    pub frames: f64,
    pub labels: Vec<MisplacedBass>,
}

/// Returns the runs of labels whose figured bass never sounds lowest, in order of time.
pub fn find_inversion_runs(piece: &PieceFit) -> Vec<InversionRun> {
    let mut runs: Vec<(usize, Vec<MisplacedBass>)> = Vec::new();
    for index in 0..piece.spans.len() {
        let Some(found) = misplaced_bass(piece, index) else { continue };
        match runs.last_mut() {
            Some((last, labels)) if *last + 1 == index => {
                labels.push(found);
                *last = index;
            }
            _ => runs.push((index, vec![found])),
        }
    }
    runs.into_iter().map(|(_, labels)| describe_run(piece, labels)).collect()
}

fn describe_run(piece: &PieceFit, labels: Vec<MisplacedBass>) -> InversionRun {
    InversionRun {
        piece: piece.id.clone(),
        analyst: piece.analyst.clone(),
        first_measure: labels[0].measure.clone(),
        last_measure: labels[labels.len() - 1].measure.clone(),
        frames: labels.iter().map(|l| l.frames).sum(),
        labels,
    }
}

/// Describes the label at `index` if its figured bass never sounds lowest and it is neither
/// over a held pedal nor left ambiguous by the notes.
fn misplaced_bass(piece: &PieceFit, index: usize) -> Option<MisplacedBass> {
    let span = &piece.spans[index];
    let bass = pitch_class(span.label.bass());
    let line = &piece.bass_line;
    let lowest = line.all_parts.classes(span.start, span.end);
    let sounds_lowest = (lowest | line.bottom_part.classes(span.start, span.end)) & 1 << bass != 0;
    let other_chord_tones = lowest & span.chord & !(1 << bass);
    if sounds_lowest || other_chord_tones == 0 || is_ambiguous(piece, span) || is_over_pedal(piece, span) {
        return None;
    }
    let name = |pc: u8| spell(span, pc);
    Some(MisplacedBass {
        measure: span.measure_name(),
        figure: span.label.figure(),
        bass: tpc_name(span.label.bass()),
        onset_lowest: line.all_parts.at(span.start).map(name),
        lowest_chord_tones: (0..12).filter(|pc| other_chord_tones & 1 << pc != 0).map(name).collect(),
        frames: span.frames(),
    })
}

/// Reports whether the notes leave the label's bass to inference:
/// fewer than two of its chord's pitch classes sound, or only one pitch class sounds at a time.
fn is_ambiguous(piece: &PieceFit, span: &LabelSpan) -> bool {
    let durations = piece.sounding.durations(span.start, span.end);
    let chord_tones_sounding =
        (0..12).filter(|pc| span.chord & 1 << pc != 0 && durations[*pc] > 1e-9).count();
    chord_tones_sounding < 2 || piece.bass_line.all_parts.is_single_line(span.start, span.end)
}

/// Reports whether one pitch class is lowest throughout the label, over all parts or in the bottom part,
/// and stays lowest through another label, so that the label names a chord above a pedal.
/// Rests and other notes of up to an eighth note do not interrupt the held pitch class.
fn is_over_pedal(piece: &PieceFit, span: &LabelSpan) -> bool {
    let line = &piece.bass_line;
    [&line.all_parts, &line.bottom_part].iter().any(|l| is_held_through_other_label(piece, span, l))
}

fn is_held_through_other_label(piece: &PieceFit, span: &LabelSpan, line: &LowestLine) -> bool {
    let Some(held) = line.sustained(span.start, span.end) else { return false };
    let (start, end) = line.held_extent(span.start, span.end, held);
    let is_other_label =
        |other: &LabelSpan| other.start < end && other.end > start && other.label != span.label;
    piece.spans.iter().any(is_other_label)
}

/// Spells a pitch class as the label's chord spells it, or by its common name.
fn spell(span: &LabelSpan, pc: u8) -> String {
    let member: Option<&Tpc> = span.pitches.iter().find(|p| pitch_class(**p) == pc);
    member.map_or_else(|| PITCH_CLASS_NAMES[pc as usize].to_string(), |tpc| tpc_name(*tpc))
}

pub const PITCH_CLASS_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
