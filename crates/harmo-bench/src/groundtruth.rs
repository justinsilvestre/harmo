//! Loads ground-truth harmonies and places them on the score's timeline.

pub(crate) mod fragments;
pub mod measures;

use harmo::pitch::{Tpc, pitch_class, tpc_from_name};
use harmo::score::model::{Measure, Note, Offset, Score};
use harmo::theory::chord::{Chord, classify};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use measures::{AnalysisMeasure, locate_measures};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct File {
    harmonies: Vec<Harmony>,
}

#[derive(Deserialize)]
struct Harmony {
    measure: i64,
    measure_suffix: String,
    offset: f64,
    key: KeyName,
    tonicized_key: Option<KeyName>,
    root: String,
    bass: String,
    pitches: Vec<String>,
    /// Why the harmony is left out of the benchmark, when the label is known to be wrong.
    #[serde(default)]
    excluded: Option<String>,
    /// The type of the cadence that arrives on the harmony, as DCML abbreviates it, if one does.
    #[serde(default)]
    cadence: Option<String>,
    /// Whether the analysis ends a phrase on the harmony.
    #[serde(default)]
    phrase_end: bool,
    /// Whether the DCML table that the analysis comes from ends a phrase on the harmony.
    #[serde(default)]
    dcml_phrase_end: bool,
}

#[derive(Deserialize)]
struct KeyName {
    tonic: String,
    mode: String,
}

/// A ground-truth harmony starting at a time; `None` marks a label that could not be decoded or was excluded.
pub type TimedLabel = (Offset, Option<Label>);

/// A ground-truth harmony placed on the score's timeline, with the measure the analysis gives it.
#[derive(Clone, Debug)]
pub struct PlacedHarmony {
    pub time: Offset,
    /// `None` when the label could not be decoded or was excluded.
    pub label: Option<Label>,
    pub is_excluded: bool,
    /// True when the analysis places the label past the end of its bar in the score,
    /// which happens when the analysis and the score disagree on the meter.
    pub is_beyond_bar: bool,
    pub measure: i64,
    pub measure_suffix: String,
    /// The spelled pitches of the chord the label stands for, including added tones.
    pub pitches: Vec<Tpc>,
    /// The type of the cadence that arrives on the harmony, as DCML abbreviates it, if one does.
    pub cadence: Option<String>,
    /// Whether the analysis ends a phrase on the harmony.
    pub is_phrase_end: bool,
    /// Whether the DCML table that the analysis comes from ends a phrase on the harmony.
    /// Cadence detection does not count these, since the same analysis labels its cadences.
    pub is_dcml_phrase_end: bool,
}

/// Loads a ground-truth file and returns its labels in time order.
/// Harmonies in measures that the score lacks are dropped.
pub fn load_labels(path: &Path, score: &Score) -> Result<Vec<TimedLabel>, String> {
    Ok(load_harmonies(path, score)?.into_iter().map(|h| (h.time, h.label)).collect())
}

/// Loads a ground-truth file and returns its harmonies in time order,
/// dropping those in measures that the score lacks.
pub fn load_harmonies(path: &Path, score: &Score) -> Result<Vec<PlacedHarmony>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file: File = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let references: Vec<AnalysisMeasure> =
        file.harmonies.iter().map(|h| (h.measure, h.measure_suffix.as_str())).collect();
    let fit = |index: usize, bar: &Measure| chord_tone_share(&file.harmonies[index], &score.notes, bar);
    let (bars, located) = locate_measures(&score.measures, &references, fit);
    let place = |(harmony, bar): (&Harmony, Option<usize>)| {
        let bar = &bars[bar?];
        let time = time_in(bar, harmony.offset);
        Some(PlacedHarmony {
            time,
            label: decode(harmony),
            is_excluded: harmony.excluded.is_some(),
            is_beyond_bar: time >= bar.start + bar.duration - 1e-6,
            measure: harmony.measure,
            measure_suffix: harmony.measure_suffix.clone(),
            pitches: harmony.pitches.iter().filter_map(|p| tpc_from_name(p)).collect(),
            cadence: harmony.cadence.clone(),
            is_phrase_end: harmony.phrase_end,
            is_dcml_phrase_end: harmony.dcml_phrase_end,
        })
    };
    let mut harmonies: Vec<PlacedHarmony> = file.harmonies.iter().zip(located).filter_map(place).collect();
    harmonies.sort_by(|a, b| a.time.total_cmp(&b.time));
    Ok(harmonies)
}

/// Returns the share of the bar's sounding duration that belongs to the harmony's pitch classes.
fn chord_tone_share(harmony: &Harmony, notes: &[Note], bar: &Measure) -> f64 {
    let classes: Vec<u8> = harmony.pitches.iter().filter_map(|p| tpc_from_name(p)).map(pitch_class).collect();
    let end = bar.start + bar.duration;
    let in_bar = notes.iter().filter(|n| n.onset >= bar.start - 1e-6 && n.onset < end - 1e-6);
    let (matching, total) = in_bar.fold((0.0, 0.0), |(matching, total), note| {
        let is_chord_tone = classes.contains(&pitch_class(note.tpc));
        (matching + if is_chord_tone { note.duration } else { 0.0 }, total + note.duration)
    });
    if total > 0.0 { matching / total } else { 0.0 }
}

/// Places an offset within a measure on the timeline.
/// RomanText counts a pickup measure's beats as if the measure were complete,
/// so offsets beyond a pickup's actual length are pulled back.
fn time_in(measure: &Measure, offset: f64) -> Offset {
    let shortfall = measure.nominal_duration() - measure.duration;
    let is_beyond_pickup = shortfall > 1e-6 && offset >= measure.duration - 1e-6;
    measure.start + if is_beyond_pickup { (offset - shortfall).max(0.0) } else { offset }
}

fn decode(harmony: &Harmony) -> Option<Label> {
    if harmony.excluded.is_some() {
        return None;
    }
    let key = Key::parse(&harmony.key.tonic, &harmony.key.mode)?;
    let tonicized = match &harmony.tonicized_key {
        Some(name) => Some(Key::parse(&name.tonic, &name.mode)?),
        None => None,
    };
    let root = tpc_from_name(&harmony.root)?;
    let pitches: Option<Vec<_>> = harmony.pitches.iter().map(|p| tpc_from_name(p)).collect();
    let chord = Chord::new(root, classify(root, &pitches?));
    Some(Label::new(key, tonicized, chord, tpc_from_name(&harmony.bass)?))
}
