//! A probe of the moments where two experts name different chords: one record for each slice and pair of labels,
//! with each expert's chord, how far the engine takes it by several delays after the moment (`Stage`), how well the
//! notes under its label bear it out, and the chords offered at the end of the piece.

use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::layer::ChordName;
use harmo::offers::layer::heard::layer_offers_at;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::{offered_from, too_costly};
use harmo::pitch::pitch_class;
use harmo::score::frames::{FRAME, frame_slices};
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;
use harmo_bench::compare_runs::position::place_at;
use harmo_bench::offered::lists::reading_text;
use harmo_bench::runner::{BenchPiece, EvalConfig};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;

/// The delays after the moment, in quarter notes, at which each expert's chord is looked for.
const DELAYS: [f64; 4] = [0.0, 2.0, 8.0, 1e6];

/// How far the engine takes a chord at a moment.
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Offered,
    /// Chosen, but left out by its cost.
    Costly,
    /// Read by a history that leads to a state held, but not chosen: the notes do not bear it out.
    NotBorneOut,
    /// Read by no history that leads to a state held.
    NotHeld,
}

#[derive(Serialize)]
pub struct Expert {
    /// The label, as the run files write it.
    pub label: String,
    pub chord: String,
    /// The chord the same expert labels before and after this one, with the time in quarter notes to each.
    pub before: Option<(String, f64)>,
    pub after: Option<(String, f64)>,
    /// The length of the expert's chord, in quarter notes, over all its labels in a row.
    pub length: f64,
    pub stages: Vec<Stage>,
    /// Why its cost leaves it out at the end, where it does.
    pub reason: Option<String>,
    /// How many of the chord's members sound in the slice, and under the expert's chord, and how many it has.
    pub members: (usize, usize, usize),
    /// The share of the sounding notes, by duration, that are members of the chord: in the slice, and under the
    /// expert's chord.
    pub fit: (f64, f64),
    /// Whether the chord's bass is the lowest note of the slice, and of some slice under the expert's chord.
    pub bass: (bool, bool),
}

#[derive(Serialize)]
pub struct Record {
    pub piece: String,
    pub sets: Vec<String>,
    pub place: String,
    pub time: f64,
    pub first_frame: usize,
    pub frames: usize,
    pub thin: bool,
    pub experts: [Expert; 2],
    pub offered: Vec<String>,
}

/// How far the engine takes each chord at a moment, and why each chord too costly is left out, by the chord's name.
type Stages = (HashMap<String, Stage>, HashMap<String, String>);

pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<Record> {
    let pairs: Vec<&BenchPiece> = pieces.iter().filter(|piece| piece.analyses.len() >= 2).collect();
    pairs.par_iter().flat_map_iter(|piece| piece_records(piece, rules, config)).collect()
}

fn piece_records(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<Record> {
    let slices = &piece.slices;
    let analysis = analyze(slices, rules, &config.offers.engine);
    let experts = [&piece.analyses[0].1, &piece.analyses[1].1];
    let count = experts[0].len().min(experts[1].len());
    let frame_slice = frame_slices(slices, count);
    let judged = config.judged();
    let mut found = Vec::new();
    let mut frame = 0;
    while frame < count {
        let (Some(a), Some(b)) = (experts[0][frame], experts[1][frame]) else {
            frame += 1;
            continue;
        };
        if ChordName::of(&a) == ChordName::of(&b) {
            frame += 1;
            continue;
        }
        let at = frame_slice[frame];
        let end = (frame + 1..count)
            .find(|&f| frame_slice[f] != at || experts[0][f] != Some(a) || experts[1][f] != Some(b))
            .unwrap_or(count);
        let stages: Vec<Stages> = DELAYS
            .iter()
            .map(|&delay| stages_at(&Heard::at(&analysis, slices, at, delay), &judged))
            .collect();
        let offered = layer_offers_at(&analysis, slices, at, &judged.offers).chords;
        let expert = |labels: &[Option<Label>], label: Label| {
            expert_at(slices, (labels, &frame_slice), (frame, at), label, &stages)
        };
        found.push(Record {
            piece: piece.id.clone(),
            sets: piece.sets.clone(),
            place: place_at(&piece.measures, frame as f64 * FRAME).unwrap_or_default(),
            time: frame as f64 * FRAME,
            first_frame: frame,
            frames: end - frame,
            thin: piece.thin.get(frame).copied().unwrap_or(false),
            experts: [expert(experts[0], a), expert(experts[1], b)],
            offered: offered.into_iter().map(ChordName::name).collect(),
        });
        frame = end;
    }
    found
}

/// How far the engine takes each chord at the moment, and why each chord too costly is left out.
fn stages_at(heard: &Heard, config: &EvalConfig) -> Stages {
    let (mut stages, mut reasons) = (HashMap::new(), HashMap::new());
    if let Some(every) = OfferPool::with_every_past(heard) {
        for label in every.read_hypotheses().filter_map(|(_, label)| label) {
            stages.insert(ChordName::of(&label).name(), Stage::NotBorneOut);
        }
    }
    if let Some(pool) = OfferPool::for_offers(heard, &config.offers) {
        for (label, reason) in too_costly(heard, &pool, &config.offers) {
            stages.insert(ChordName::of(&label).name(), Stage::Costly);
            reasons.insert(ChordName::of(&label).name(), reason);
        }
        for label in offered_from(heard, &pool, &config.offers) {
            stages.insert(ChordName::of(&label).name(), Stage::Offered);
        }
    }
    (stages, reasons)
}

fn expert_at(
    slices: &[Slice],
    (labels, frame_slice): (&[Option<Label>], &[usize]),
    (frame, at): (usize, usize),
    label: Label,
    stages: &[Stages],
) -> Expert {
    let name = ChordName::of(&label);
    let same = |f: usize| labels[f].is_some_and(|l| ChordName::of(&l) == name);
    let first = (0..=frame).rev().take_while(|&f| same(f)).last().unwrap_or(frame);
    let end = (frame..labels.len()).take_while(|&f| same(f)).last().unwrap_or(frame) + 1;
    let quarters = |frames: usize| frames as f64 * FRAME;
    let neighbour = |f: Option<usize>| f.and_then(|f| labels.get(f).copied().flatten());
    let chord = label.chord();
    let members: Vec<u8> = chord.members().map(pitch_class).collect();
    let is_member = |midi: i32| members.contains(&(midi.rem_euclid(12) as u8));
    let span = frame_slice[first]..=frame_slice[(end - 1).min(frame_slice.len() - 1)];
    let heard = |slices: &[Slice]| {
        members
            .iter()
            .filter(|&&m| slices.iter().any(|s| s.notes.iter().any(|n| n.midi.rem_euclid(12) as u8 == m)))
            .count()
    };
    let fit = |slices: &[Slice]| {
        let (mut inside, mut all) = (0.0, 0.0);
        for (slice, note) in slices.iter().flat_map(|s| s.notes.iter().map(move |n| (s, n))) {
            all += slice.duration;
            inside += if is_member(note.midi) { slice.duration } else { 0.0 };
        }
        if all > 0.0 { inside / all } else { 1.0 }
    };
    let bass = pitch_class(label.bass()) as i32;
    let is_lowest =
        |s: &Slice| s.notes.iter().map(|n| n.midi).min().is_some_and(|midi| midi.rem_euclid(12) == bass);
    Expert {
        label: reading_text(&label),
        chord: name.name(),
        before: neighbour(first.checked_sub(1)).map(|l| (ChordName::of(&l).name(), quarters(frame - first))),
        after: neighbour(Some(end)).map(|l| (ChordName::of(&l).name(), quarters(end - frame))),
        length: quarters(end - first),
        stages: stages.iter().map(|(s, _)| s.get(&name.name()).copied().unwrap_or(Stage::NotHeld)).collect(),
        reason: stages.last().and_then(|(_, r)| r.get(&name.name()).cloned()),
        members: (heard(&slices[at..=at]), heard(&slices[span.clone()]), members.len()),
        fit: (fit(&slices[at..=at]), fit(&slices[span.clone()])),
        bass: (is_lowest(&slices[at]), slices[span].iter().any(is_lowest)),
    }
}
