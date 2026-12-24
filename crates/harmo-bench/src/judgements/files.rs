//! Reads the files of the rounds: which hold places, which hold verdicts, and what each place asks about. The rounds wrote
//! their places in several forms, told apart here by the fields they have.

use super::{Judged, Judgement, Judgements, Subject};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// One entry of a file: a place to judge, which names a piece, or a verdict on one, which does not.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Entry {
    name: Option<String>,
    piece: Option<String>,
    time: Option<f64>,
    /// What was judged, as a whole reading, a chord or a key, and the layer that says which.
    judged: Option<Value>,
    layer: Option<String>,
    key: Option<Value>,
    reading: Option<Value>,
    engine: Option<Value>,
    chord: Option<Value>,
    verdict: Option<String>,
    reason: Option<String>,
}

/// The places described in each folder, by name.
type Places = HashMap<PathBuf, HashMap<String, Vec<Entry>>>;

pub fn read(rounds: &Path) -> Result<Judgements, String> {
    let files = json_files(rounds)?;
    let entries: Vec<(PathBuf, Vec<Entry>)> =
        files.into_iter().filter_map(|path| Some((path.clone(), entries_of(&path)?))).collect();
    let mut places: Places = HashMap::new();
    for (path, entries) in &entries {
        let folder = places.entry(path.parent().unwrap_or(rounds).to_path_buf()).or_default();
        for entry in entries.iter().filter(|entry| entry.piece.is_some()) {
            folder.entry(entry.name.clone().unwrap_or_default()).or_default().push(entry.clone());
        }
    }
    let mut judgements = Judgements::default();
    for (path, entries) in &entries {
        let by = path.strip_prefix(rounds).unwrap_or(path).display().to_string();
        for entry in entries.iter().filter(|entry| entry.piece.is_none() && entry.verdict.is_some()) {
            match described(entry, path, (rounds, &places)) {
                Some(described) => described
                    .iter()
                    .find_map(|place| judged(place, entry, &by))
                    .into_iter()
                    .for_each(|judged| judgements.add(judged)),
                None if !judgements.unplaced.contains(&by) => judgements.unplaced.push(by.clone()),
                None => {}
            }
        }
    }
    judgements.by_piece.values_mut().for_each(|judged| judged.sort_by(|a, b| a.time.total_cmp(&b.time)));
    Ok(judgements)
}

/// The JSON files under a folder, in the order of their paths.
fn json_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let read = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut paths: Vec<PathBuf> = read.filter_map(|entry| Some(entry.ok()?.path())).collect();
    paths.sort();
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            files.extend(json_files(&path)?);
        } else if path.extension().is_some_and(|extension| extension == "json") {
            files.push(path);
        }
    }
    Ok(files)
}

/// The entries of a file that lists named places or verdicts, or nothing for a file of another kind.
fn entries_of(path: &Path) -> Option<Vec<Entry>> {
    let values: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let entries = values.into_iter().filter_map(|value| serde_json::from_value::<Entry>(value).ok());
    let named: Vec<Entry> = entries.filter(|entry| entry.name.is_some()).collect();
    (!named.is_empty()).then_some(named)
}

/// The descriptions of the place that a verdict names, from the nearest folder above the judge's file that has some.
fn described<'a>(
    verdict: &Entry,
    path: &Path,
    (rounds, places): (&Path, &'a Places),
) -> Option<&'a Vec<Entry>> {
    let folders = path.ancestors().skip(1).take_while(|folder| folder.starts_with(rounds));
    let name = verdict.name.as_ref()?;
    folders.filter_map(|folder| places.get(folder)?.get(name)).next()
}

/// A verdict on the reading that a place asks about, or nothing where it asks about something else, such as a cadence.
fn judged(place: &Entry, verdict: &Entry, by: &str) -> Option<Judged> {
    let (subject, named) = subject_of(place)?;
    let judgement = Judgement {
        verdict: verdict.verdict.clone()?,
        reason: verdict.reason.clone().unwrap_or_default(),
        by: by.to_string(),
    };
    let (piece, time) = (place.piece.clone()?, place.time?);
    Some(Judged { piece, time, subject, named, judgements: vec![judgement] })
}

/// What a place asks about, and its name: "A: ii7", "B mm7 7" or "f#".
fn subject_of(place: &Entry) -> Option<(Subject, String)> {
    let text = |value: &Option<Value>| match value {
        Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
        _ => None,
    };
    if let Some(judged) = text(&place.judged) {
        return match place.layer.as_deref() {
            Some("key") => Some((Subject::Key, judged)),
            Some("unsettled") => None,
            _ => Some(reading_or_chord(judged)),
        };
    }
    if let Some(key) = text(&place.key) {
        return Some((Subject::Key, key.split(' ').next()?.to_string()));
    }
    if let Some(reading) = text(&place.reading).or(text(&place.engine)) {
        return is_reading(&reading).then_some((Subject::Reading, reading));
    }
    // A chord is written "A M 64 (A major triad, second inversion)" or "I64 in Eb (E-flat major), as a Roman numeral".
    let chord = text(&place.chord)?;
    let named = chord.split(" (").next()?;
    Some(match named.split_once(" in ") {
        Some((figure, key)) => (Subject::Reading, format!("{key}: {figure}")),
        None => (Subject::Chord, named.to_string()),
    })
}

fn reading_or_chord(judged: String) -> (Subject, String) {
    let subject = if is_reading(&judged) { Subject::Reading } else { Subject::Chord };
    (subject, judged)
}

fn is_reading(text: &str) -> bool {
    text.split_once(": ").is_some_and(|(key, figure)| key.len() <= 3 && !figure.contains(' '))
}
