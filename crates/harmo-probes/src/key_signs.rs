//! A probe of how often the experts' own keys would not be in play if a key came into play only at a sign in
//! the notes (`rules::key::sign`): each expert's labels are walked as a listener's hearing, and at each change of
//! key the listener goes on holding the key before until a chord of the expert's new area carries a sign of it.
//! The frames of the area before that chord count as out of play, by the kind of the chord where the expert
//! changed key.

use harmo::engine::model::{Category, Function, Reading};
use harmo::rules::function::vocabulary::interpret;
use harmo::rules::key::sign::{goes_on_in, is_diatonic_chord, sign_of};
use harmo::score::frames::frame_slices;
use harmo::score::slicing::Slice;
use harmo::theory::diatonic::is_diatonic;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;
use rayon::prelude::*;
use std::collections::BTreeMap;

/// How far after the expert's change of key the listener may enter the key and still place the change at another
/// chord as the bench accepts it (8 quarter notes, in thirty-second-note frames).
const PLACEMENT_FRAMES: usize = 64;

/// The tallies of one or more pieces.
#[derive(Default)]
pub struct Tallies {
    /// Frames the main expert labels.
    pub frames: u64,
    /// Changes of key in the main expert's labels, and those with no sign where the expert places them.
    pub changes: u64,
    pub unsigned_changes: u64,
    /// Frames where the main expert's key is out of play, and where every expert's is.
    pub out: u64,
    pub all_out: u64,
    /// Frames out of play by the kind of chord at the expert's change of key.
    pub kinds: BTreeMap<String, u64>,
    /// The places where a change of the main expert's key has no sign, one per change.
    pub places: Vec<Place>,
}

/// A change of key in the main expert's labels where no sign points to the new key.
#[derive(Clone)]
pub struct Place {
    pub piece: usize,
    pub frame: usize,
    pub before: Option<Key>,
    pub label: Label,
    pub kind: String,
    /// The frames until the key came into play, or the area ended.
    pub frames_out: usize,
}

pub fn probe(pieces: &[BenchPiece]) -> Tallies {
    let parts: Vec<Tallies> = pieces.par_iter().enumerate().map(|(i, p)| piece_tallies(i, p)).collect();
    let mut sum = Tallies::default();
    for part in parts {
        sum.frames += part.frames;
        sum.changes += part.changes;
        sum.unsigned_changes += part.unsigned_changes;
        sum.out += part.out;
        sum.all_out += part.all_out;
        for (kind, n) in part.kinds {
            *sum.kinds.entry(kind).or_default() += n;
        }
        sum.places.extend(part.places);
    }
    sum
}

/// What one expert's hearing gives at each frame: whether the key is out of play, and the kind.
struct Walk {
    out: Vec<bool>,
    places: Vec<(usize, Option<Key>, Label, String, usize)>,
    changes: u64,
}

fn walk(piece: &BenchPiece, labels: &[Option<Label>], at: &[usize]) -> Walk {
    let mut walk = Walk { out: vec![false; labels.len()], places: Vec::new(), changes: 0 };
    let (mut held, mut previous): (Option<Key>, Option<Label>) = (None, None);
    let mut pending: Option<usize> = None;
    let mut area_key: Option<Key> = None;
    let mut area = Area::default();
    for frame in 0..labels.len() {
        let Some(label) = labels[frame] else { continue };
        let starts_run = previous != Some(label) || frame == 0 || labels[frame - 1].is_none();
        if label.key != area_key.unwrap_or(label.key) || area_key.is_none() {
            if let Some(index) = pending.take() {
                walk.places[index].4 = frame - walk.places[index].0;
            }
            if area_key.is_some() {
                walk.changes += 1;
            }
            area_key = Some(label.key);
            area.ruled_out = false;
        }
        if starts_run && held != Some(label.key) {
            let before = previous.map(|p| reading_in(p, held));
            let next = Reading { chord: label.chord(), function: function_of(&label) };
            let sign = sign_of(held, before, (&next, label.bass()), (&piece.slices, at[frame]));
            if sign.is_some() {
                if let Some(index) = pending.take() {
                    walk.places[index].4 = frame - walk.places[index].0;
                }
                let borne = held.is_some_and(|b| !is_diatonic(label.chord(), b));
                area = Area { before: held, borne, ruled_out: false };
                held = Some(label.key);
            } else if pending.is_none() && !walk.places.iter().any(|p| p.0 == frame) {
                walk.places.push((frame, held, label, kind_of(held, &label), 0));
                pending = Some(walk.places.len() - 1);
            }
        }
        let in_area = held == Some(label.key) && previous.is_some_and(|p| p.key == label.key);
        if starts_run && in_area && !area.ruled_out {
            let (previous, slice) = (previous.expect("in the area"), &piece.slices[at[frame]]);
            if let Some(reason) = area.contradiction(previous, label, slice) {
                area.ruled_out = true;
                if let Some(index) = pending.take() {
                    walk.places[index].4 = frame - walk.places[index].0;
                }
                walk.places.push((frame, held, label, format!("ruled out in the key: {reason}"), 0));
                pending = Some(walk.places.len() - 1);
            }
        }
        walk.out[frame] = held != Some(label.key) || area.ruled_out;
        previous = Some(label);
    }
    if let Some(index) = pending {
        walk.places[index].4 = labels.len() - walk.places[index].0;
    }
    walk
}

/// What the listener remembers of the area of the key held: the key before it, and whether a chord the key before
/// lacks or a cadence has borne it out; and whether a test has taken the key out of play.
#[derive(Default)]
struct Area {
    before: Option<Key>,
    borne: bool,
    ruled_out: bool,
}

impl Area {
    /// Returns why a test takes the expert's key out of play at a new label in its area, if one does, and
    /// remembers what bears the area out.
    fn contradiction(&mut self, previous: Label, label: Label, slice: &Slice) -> Option<&'static str> {
        let next = expert_reading(label);
        let reason = self
            .before
            .filter(|&b| !self.borne && goes_on_in(b, &next))
            .map(|_| "music goes on in the key before");
        let cadence = is_root_dominant(previous, label.key)
            && label.root == label.key.tonic
            && label.inversion == 0
            && slice.metric_level >= 3;
        self.borne |= cadence || self.before.is_some_and(|b| !is_diatonic(label.chord(), b));
        reason
    }
}

fn is_root_dominant(label: Label, key: Key) -> bool {
    use harmo::theory::chord::Quality;
    matches!(label.quality, Quality::Major | Quality::DominantSeventh)
        && label.root == key.tonic + 1
        && label.inversion == 0
}

/// Returns the expert's label as a reading in its key, with the category the vocabulary gives it there.
pub(crate) fn expert_reading(label: Label) -> Reading {
    let chord = label.chord();
    let function = interpret(label.key, chord)
        .into_iter()
        .find(|f| f.tonicized == label.tonicized)
        .unwrap_or(Function { key: label.key, tonicized: label.tonicized, category: Category::Chromatic });
    Reading { chord, function }
}

/// Returns the reading of an expert's chord as a history holding `held` reads it: applied to a key where the
/// key held reads it so, or else as the expert reads it.
fn reading_in(label: Label, held: Option<Key>) -> Reading {
    let chord = label.chord();
    let function = held
        .and_then(|key| interpret(key, chord).into_iter().find(|f| f.category == Category::Applied))
        .unwrap_or_else(|| function_of(&label));
    Reading { chord, function }
}

fn function_of(label: &Label) -> Function {
    let category = if label.tonicized.is_some() { Category::Applied } else { Category::Diatonic };
    Function { key: label.key, tonicized: label.tonicized, category }
}

/// Names the kind of chord at which an expert enters a key that no sign points to.
fn kind_of(held: Option<Key>, label: &Label) -> String {
    let (chord, key) = (label.chord(), label.key);
    let Some(held) = held else {
        return "opening on a chord not diatonic in the key".into();
    };
    let relation = relation(held, key);
    let new = is_diatonic_chord(chord, key);
    let old_readings = interpret(held, chord);
    let old = old_readings.iter().any(|f| f.category == Category::Diatonic);
    let what = match (new, old) {
        (true, true) => "common chord, no note of the new key ahead".to_string(),
        (false, _) => format!(
            "chord not diatonic in the new key ({})",
            if label.tonicized.is_some() { "applied" } else { "mixture or chromatic" }
        ),
        (true, false) => {
            let categories: Vec<String> = old_readings.iter().map(|f| format!("{:?}", f.category)).collect();
            let read =
                if categories.is_empty() { "nothing (no reading)".to_string() } else { categories.join("/") };
            format!("diatonic in the new key, read in the old as {read}")
        }
    };
    format!("{what}; {relation}")
}

fn relation(held: Key, key: Key) -> &'static str {
    let distance = (signature(held) - signature(key)).abs();
    match distance {
        _ if held.tonic == key.tonic => "parallel",
        0 => "relative",
        1 => "closely related",
        _ => "distant",
    }
}

/// The number of sharps in the key's signature, flats counted below zero.
fn signature(key: Key) -> i32 {
    use harmo::theory::key::Mode;
    let tonic = key.tonic;
    match key.mode {
        Mode::Major => tonic,
        Mode::Minor => tonic - 3,
    }
}

fn piece_tallies(piece_index: usize, piece: &BenchPiece) -> Tallies {
    let count = piece.analyses[0].1.len();
    let at = frame_slices(&piece.slices, count);
    let walks: Vec<Walk> = piece.analyses.iter().map(|(_, labels)| walk(piece, labels, &at)).collect();
    let mut tallies = Tallies { changes: walks[0].changes, ..Tallies::default() };
    let main = &walks[0];
    let kind_at = |frame: usize| {
        let place = main.places.iter().rev().find(|p| p.0 <= frame && frame < p.0 + p.4)?;
        let when = if frame - place.0 < PLACEMENT_FRAMES { "within 8 qn" } else { "beyond 8 qn" };
        Some(format!("{when}: {}", place.3))
    };
    for frame in 0..count {
        if piece.analyses[0].1[frame].is_none() {
            continue;
        }
        tallies.frames += 1;
        if !main.out[frame] {
            continue;
        }
        tallies.out += 1;
        let every = walks
            .iter()
            .zip(&piece.analyses)
            .all(|(w, (_, l))| l.get(frame).copied().flatten().is_none() || w.out[frame]);
        tallies.all_out += u64::from(every);
        *tallies.kinds.entry(kind_at(frame).unwrap_or_else(|| "(none)".into())).or_default() += 1;
    }
    tallies.unsigned_changes = main.places.iter().filter(|p| p.1.is_some()).count() as u64;
    tallies.places = main
        .places
        .iter()
        .map(|p| Place {
            piece: piece_index,
            frame: p.0,
            before: p.1,
            label: p.2,
            kind: p.3.clone(),
            frames_out: p.4,
        })
        .collect();
    tallies
}

/// Prints the tallies.
pub fn print(tallies: &Tallies) {
    let share = |n: u64| 100.0 * n as f64 / tallies.frames.max(1) as f64;
    println!("labelled frames: {}", tallies.frames);
    println!(
        "main expert's changes of key: {}, with no sign where the expert places them: {}",
        tallies.changes, tallies.unsigned_changes
    );
    println!(
        "main expert's key out of play: {:.2}% of frames; every expert's: {:.2}%",
        share(tallies.out),
        share(tallies.all_out)
    );
    let mut kinds: Vec<_> = tallies.kinds.iter().collect();
    kinds.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    for when in ["within 8 qn", "beyond 8 qn"] {
        let total: u64 = kinds.iter().filter(|(k, _)| k.starts_with(when)).map(|(_, n)| **n).sum();
        println!("  {when} of the expert's change: {:.2}%", share(total));
        for (kind, n) in kinds.iter().filter(|(k, _)| k.starts_with(when)) {
            println!("    {}: {:.2}%", &kind[when.len() + 2..], share(**n));
        }
    }
}

pub mod lapse;
