//! A probe of the moments where two experts name different chords (round 62): for each expert chord that the
//! chords offered two bars on leave out, whether it was offered two quarter notes after the moment, and how far
//! below the best the search held it at each time, if it held it at all.

use super::frames::frame_slices;
use super::layer_offers::{ChordName, by_shortfall};
use super::offer_pool::OfferPool;
use super::probe_both_chords_bass::bass_place;
use super::runner::{BenchPiece, EvalConfig, slice_values_by_frame, top_frames};
use crate::compare_runs::position::place_of;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::{Analysis, analyze};
use crate::heard::Heard;
use crate::theory::chord::Chord;
use crate::theory::label::Label;
use rayon::prelude::*;
use serde::Serialize;

/// One expert chord left out two bars on, over a run of frames with the same labels and offers.
#[derive(Clone, Serialize)]
pub struct MissedChord {
    pub piece: String,
    pub place: String,
    pub frames: usize,
    /// How the two experts' chords differ.
    pub kind: &'static str,
    /// The label whose chord is left out, and the other expert's.
    pub missed: String,
    pub other: String,
    /// Whether the missed label is the main expert's.
    pub main: bool,
    /// What became of the chord: see `fate`.
    pub fate: &'static str,
    /// Where the missed chord's bass stands in the music: see `bass_place`.
    pub bass: &'static str,
    /// Its shortfall below the best and its rank among the distinct chords held, at each time, if held.
    pub early: Option<(f32, usize)>,
    /// The same, in the beam after the moment's own slice.
    pub at_once: Option<(f32, usize)>,
    pub late: Option<(f32, usize)>,
    /// The chords offered at each time, written in the missed label's key.
    pub offered_early: Vec<String>,
    pub offered_late: Vec<String>,
}

/// Returns every expert chord that the chords offered `settled_lag` after the moment leave out where two
/// experts name different chords.
pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<MissedChord> {
    let found = pieces.par_iter().filter(|piece| piece.analyses.len() >= 2);
    found.flat_map_iter(|piece| piece_missed(piece, rules, config)).collect()
}

/// The chords held at a frame: each distinct chord with its shortfall, best first; and those offered.
#[derive(Clone, Default)]
struct HeldChords {
    held: Vec<(ChordName, f32)>,
    offered: Vec<ChordName>,
}

impl HeldChords {
    fn find(&self, chord: &ChordName) -> Option<(f32, usize)> {
        let rank = self.held.iter().position(|(held, _)| held == chord)?;
        Some((self.held[rank].1, rank + 1))
    }
}

fn piece_missed(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<MissedChord> {
    let analysis = analyze(&piece.slices, rules, &config.engine);
    let count = top_frames(&analysis, piece).len();
    let early = held_frames(&analysis, piece, count, config);
    let at_once = held_frames(&analysis, piece, count, &EvalConfig { offer_lag: 0.0, ..config.clone() });
    let late = held_frames(&analysis, piece, count, &config.settled());
    let slice_of = frame_slices(&piece.slices, count);
    let mut missed: Vec<MissedChord> = Vec::new();
    for (i, j) in (0..piece.analyses.len()).flat_map(|i| (i + 1..piece.analyses.len()).map(move |j| (i, j))) {
        for frame in 0..count {
            let label = |e: usize| piece.analyses[e].1.get(frame).copied().flatten();
            let (Some(a), Some(b)) = (label(i), label(j)) else { continue };
            if ChordName::of(&a) == ChordName::of(&b) {
                continue;
            }
            if std::env::var_os("HARMO_BOTH_RATE").is_some() {
                let both = [a, b].iter().all(|l| late[frame].offered.contains(&ChordName::of(l)));
                eprintln!("BOTHRATE\t{}\t{}", kind(&a, &b), both as u8);
            }
            for (missing, other, expert) in [(a, b, i), (b, a, j)] {
                let chord = ChordName::of(&missing);
                if late[frame].offered.contains(&chord) {
                    continue;
                }
                let found = MissedChord {
                    piece: piece.id.clone(),
                    place: place_of(&piece.measures, frame).unwrap_or_default(),
                    frames: 1,
                    kind: kind(&missing, &other),
                    missed: text(&missing),
                    other: text(&other),
                    main: expert == 0,
                    fate: fate(early[frame].offered.contains(&chord), &early[frame], &late[frame], &chord),
                    bass: missed_bass(piece, &slice_of, (expert, frame), &missing),
                    early: early[frame].find(&chord),
                    at_once: at_once[frame].find(&chord),
                    late: late[frame].find(&chord),
                    offered_early: early[frame].offered.iter().map(|c| chord_text(c, &missing)).collect(),
                    offered_late: late[frame].offered.iter().map(|c| chord_text(c, &missing)).collect(),
                };
                match missed.last_mut().filter(|last| continues(last, &found)) {
                    Some(last) => last.frames += 1,
                    None => missed.push(found),
                }
            }
        }
    }
    missed
}

fn continues(last: &MissedChord, next: &MissedChord) -> bool {
    last.missed == next.missed
        && last.other == next.other
        && last.fate == next.fate
        && last.bass == next.bass
        && last.offered_late == next.offered_late
        && last.offered_early == next.offered_early
}

/// Names where the missed label's bass stands around the frame, within the run of frames the expert gives that label.
fn missed_bass(
    piece: &BenchPiece,
    slice_of: &[usize],
    (expert, frame): (usize, usize),
    missing: &Label,
) -> &'static str {
    let labels = &piece.analyses[expert].1;
    let same = |f: &usize| labels[*f] == labels[frame];
    let first = (0..=frame).rev().take_while(same).last().unwrap_or(frame);
    let last = (frame..labels.len().min(slice_of.len())).take_while(same).last().unwrap_or(frame);
    bass_place(&piece.slices, missing.bass(), slice_of[frame], (slice_of[first], slice_of[last]))
}

/// Names what became of a chord left out two bars on.
fn fate(offered_early: bool, early: &HeldChords, late: &HeldChords, chord: &ChordName) -> &'static str {
    match (offered_early, early.find(chord).is_some(), late.find(chord).is_some()) {
        (true, _, true) => "offered early, held late below the offers",
        (true, _, false) => "offered early, not held late",
        (false, true, true) => "held early below the offers, held late",
        (false, true, false) => "held early below the offers, not held late",
        (false, false, true) => "not held early, held late",
        (false, false, false) => "not held early or late",
    }
}

/// How two chords differ.
fn kind(a: &Label, b: &Label) -> &'static str {
    let (x, y) = (ChordName::of(a), ChordName::of(b));
    let triad = |c: &ChordName| c.quality.triad().unwrap_or(c.quality);
    if x.root == y.root && x.quality == y.quality {
        "inversion"
    } else if x.root == y.root && triad(&x) == triad(&y) {
        if x.inversion == y.inversion { "seventh" } else { "seventh and inversion" }
    } else if x.root == y.root {
        "quality"
    } else {
        let interval = (crate::pitch::pitch_class(x.root) as i32 - crate::pitch::pitch_class(y.root) as i32)
            .rem_euclid(12);
        match interval {
            3 | 4 | 8 | 9 => "root a third",
            5 | 7 => "root a fifth",
            _ => "root other",
        }
    }
}

fn text(label: &Label) -> String {
    format!("{}: {}", label.key.name(), label.figure())
}

fn chord_text(chord: &ChordName, within: &Label) -> String {
    let named = Chord::new(chord.root, chord.quality);
    let bass = named.members().nth(chord.inversion as usize).unwrap_or(chord.root);
    Label::new(within.key, None, named, bass).figure()
}

/// Prints the frames of missed chords by fate and by where their bass stands, each alone and by kind of difference.
pub fn print_summary(missed: &[MissedChord]) {
    let total: usize = missed.iter().map(|m| m.frames).sum();
    println!("expert chords left out two bars on: {total} frames (one per expert left out)");
    print_breakdown(missed, total, |m| m.fate);
    println!("by where the missed chord's bass stands:");
    print_breakdown(missed, total, |m| m.bass);
}

/// Prints the frames of each value of `field`, overall and by kind of difference, as shares of `total`.
fn print_breakdown(missed: &[MissedChord], total: usize, field: fn(&MissedChord) -> &'static str) {
    use std::collections::BTreeMap;
    let mut overall: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_kind: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for m in missed {
        *overall.entry(field(m)).or_default() += m.frames;
        *by_kind.entry((m.kind, field(m))).or_default() += m.frames;
        *kinds.entry(m.kind).or_default() += m.frames;
    }
    let share = |part: usize| 100.0 * part as f64 / total.max(1) as f64;
    for (value, frames) in &overall {
        println!("  {value:48} {frames:7} {:5.1}%", share(*frames));
    }
    for (kind, frames) in &kinds {
        println!("{kind}: {frames} frames, {:.1}%", share(*frames));
        for ((_, value), part) in by_kind.iter().filter(|((k, _), _)| k == kind) {
            println!("  {value:48} {part:7} {:5.1}%", share(*part));
        }
    }
}

/// Returns, for each frame, the chords held and offered for its slice `config.offer_lag` after it.
fn held_frames(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    config: &EvalConfig,
) -> Vec<HeldChords> {
    let slices = &piece.slices;
    let per_slice: Vec<HeldChords> = (0..slices.len())
        .map(|at| {
            let heard = Heard::at(analysis, slices, at, config.offer_lag);
            let offered = super::layer_frames::layer_offers_heard(&heard, config).chords;
            let Some(pool) = OfferPool::heard(&heard) else { return HeldChords::default() };
            let readings = pool
                .within(&heard, f32::INFINITY)
                .filter_map(|n| Some((pool.score(&heard, n), ChordName::of(&heard.reading_at(n, at)?))));
            let held = by_shortfall(readings, pool.best, f32::INFINITY, usize::MAX);
            HeldChords { held, offered }
        })
        .collect();
    slice_values_by_frame(slices, count, &per_slice)
}
