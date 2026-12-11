//! A probe of the moments where two experts name different keys (round 63): for each expert key that the
//! keys offered two bars on leave out, whether it was offered two quarter notes after the moment, how far
//! below the best the search held it at each time, if it held it at all, and how its best holder read the
//! moment.

use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::label_relation::keys_relation;
use harmo::offers::layer::{ChordName, by_shortfall};
use harmo::offers::offer::pool::OfferPool;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::compare_runs::position::place_of;
use harmo_bench::runner::{BenchPiece, EvalConfig, slice_values_by_frame, top_frames};
use rayon::prelude::*;
use serde::Serialize;

/// One expert key left out two bars on, over a run of frames with the same labels and offers.
#[derive(Clone, Serialize)]
pub struct MissedKey {
    pub piece: String,
    pub place: String,
    pub frames: usize,
    /// How the missed expert's key relates to the other's.
    pub kind: &'static str,
    /// Whether the two experts name the same chord.
    pub same_chord: bool,
    /// The label whose key is left out, and the other expert's.
    pub missed: String,
    pub other: String,
    /// Whether the missed label is the main expert's.
    pub main: bool,
    /// What became of the key: see `fate`.
    pub fate: &'static str,
    /// Its shortfall below the best and its rank among the distinct keys held, at each time, if held.
    pub early: Option<(f32, usize)>,
    /// The same, in the beam after the moment's own slice.
    pub at_once: Option<(f32, usize)>,
    pub late: Option<(f32, usize)>,
    /// How the best hypothesis holding the key read the moment, at each time.
    pub holder_early: Option<String>,
    pub holder_late: Option<String>,
    /// The keys offered at each time, and the first reading held two bars on.
    pub offered_early: Vec<String>,
    pub offered_late: Vec<String>,
    pub first_late: Option<String>,
    /// How far from the moment, in quarter notes, the interpretation ranked first at each time hears the missed
    /// key nearest, before the moment or since, if within 32 quarter notes.
    pub near_early: Option<f64>,
    pub near_late: Option<f64>,
}

/// Returns every expert key that the keys offered `settled_lag` after the moment leave out where two
/// experts name different keys.
pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<MissedKey> {
    let found = pieces.par_iter().filter(|piece| piece.analyses.len() >= 2);
    found.flat_map_iter(|piece| piece_missed(piece, rules, config)).collect()
}

/// The keys held at a frame: each distinct key with its shortfall, best first, and the best holder's
/// reading in each; and those offered.
#[derive(Clone, Default)]
struct HeldKeys {
    held: Vec<(Key, f32)>,
    readings: Vec<(Key, Label)>,
    offered: Vec<Key>,
    first: Option<Label>,
    near: Vec<(Key, f64)>,
}

impl HeldKeys {
    fn find(&self, key: &Key) -> Option<(f32, usize)> {
        let rank = self.held.iter().position(|(held, _)| held == key)?;
        Some((self.held[rank].1, rank + 1))
    }

    fn reading(&self, key: &Key) -> Option<String> {
        self.readings.iter().find(|(k, _)| k == key).map(|(_, l)| text(l))
    }

    fn near(&self, key: &Key) -> Option<f64> {
        self.near.iter().filter(|(k, _)| k == key).map(|(_, d)| *d).reduce(f64::min)
    }
}

fn piece_missed(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<MissedKey> {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let count = top_frames(&analysis, piece).len();
    let early = held_frames(&analysis, piece, count, config);
    let at_once = held_frames(
        &analysis,
        piece,
        count,
        &EvalConfig { offers: OfferConfig { offer_lag: 0.0, ..config.offers.clone() }, ..config.clone() },
    );
    let late = held_frames(&analysis, piece, count, &config.settled());
    let mut missed: Vec<MissedKey> = Vec::new();
    for (i, j) in (0..piece.analyses.len()).flat_map(|i| (i + 1..piece.analyses.len()).map(move |j| (i, j))) {
        for frame in 0..count {
            let label = |e: usize| piece.analyses[e].1.get(frame).copied().flatten();
            let (Some(a), Some(b)) = (label(i), label(j)) else { continue };
            if a.key == b.key {
                continue;
            }
            for (missing, other, main) in [(a, b, i == 0), (b, a, false)] {
                let key = missing.key;
                if late[frame].offered.contains(&key) {
                    continue;
                }
                let found = MissedKey {
                    piece: piece.id.clone(),
                    place: place_of(&piece.measures, frame).unwrap_or_default(),
                    frames: 1,
                    kind: kind(&missing, &other),
                    same_chord: ChordName::of(&missing) == ChordName::of(&other),
                    missed: text(&missing),
                    other: text(&other),
                    main,
                    fate: fate(early[frame].offered.contains(&key), &early[frame], &late[frame], &key),
                    early: early[frame].find(&key),
                    at_once: at_once[frame].find(&key),
                    late: late[frame].find(&key),
                    holder_early: early[frame].reading(&key),
                    holder_late: late[frame].reading(&key),
                    offered_early: early[frame].offered.iter().map(|k| k.name()).collect(),
                    offered_late: late[frame].offered.iter().map(|k| k.name()).collect(),
                    first_late: late[frame].first.as_ref().map(text),
                    near_early: early[frame].near(&key),
                    near_late: late[frame].near(&key),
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

fn continues(last: &MissedKey, next: &MissedKey) -> bool {
    last.missed == next.missed
        && last.other == next.other
        && last.fate == next.fate
        && last.offered_late == next.offered_late
        && last.offered_early == next.offered_early
        && last.holder_late == next.holder_late
}

/// Names what became of a key left out two bars on.
fn fate(offered_early: bool, early: &HeldKeys, late: &HeldKeys, key: &Key) -> &'static str {
    match (offered_early, early.find(key).is_some(), late.find(key).is_some()) {
        (true, _, true) => "offered early, held late below the offers",
        (true, _, false) => "offered early, not held late",
        (false, true, true) => "held early below the offers, held late",
        (false, true, false) => "held early below the offers, not held late",
        (false, false, true) => "not held early, held late",
        (false, false, false) => "not held early or late",
    }
}

/// How the missed label's key relates to the other's.
fn kind(missing: &Label, other: &Label) -> &'static str {
    if other.tonicized == Some(missing.key) {
        "missed key tonicized by the other"
    } else if missing.tonicized == Some(other.key) {
        "missed label tonicizes the other's key"
    } else {
        keys_relation(missing.key, other.key)
    }
}

fn text(label: &Label) -> String {
    format!("{}: {}", label.key.name(), label.figure())
}

/// Prints the frames of missed keys by kind of relation and by fate, and by fate alone.
pub fn print_summary(missed: &[MissedKey]) {
    use std::collections::BTreeMap;
    let total: usize = missed.iter().map(|m| m.frames).sum();
    let mut by_fate: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_kind: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for m in missed {
        *by_fate.entry(m.fate).or_default() += m.frames;
        *by_kind.entry((m.kind, m.fate)).or_default() += m.frames;
        *kinds.entry(m.kind).or_default() += m.frames;
    }
    let share = |part: usize| 100.0 * part as f64 / total.max(1) as f64;
    println!("expert keys left out two bars on: {total} frames (one per expert left out)");
    for (fate, frames) in &by_fate {
        println!("  {fate:48} {frames:7} {:5.1}%", share(*frames));
    }
    for (kind, frames) in &kinds {
        println!("{kind}: {frames} frames, {:.1}%", share(*frames));
        for ((_, fate), part) in by_kind.iter().filter(|((k, _), _)| k == kind) {
            println!("  {fate:48} {part:7} {:5.1}%", share(*part));
        }
    }
}

/// Returns, for each frame, the keys held and offered for its slice `config.offer_lag` after it.
fn held_frames(analysis: &Analysis, piece: &BenchPiece, count: usize, config: &EvalConfig) -> Vec<HeldKeys> {
    let slices = &piece.slices;
    let per_slice: Vec<HeldKeys> = (0..slices.len())
        .map(|at| {
            let heard = Heard::at(analysis, slices, at, config.offers.offer_lag);
            let offered = harmo::offers::layer::heard::layer_offers_heard(&heard, &config.offers).keys;
            let Some(pool) = OfferPool::heard(&heard) else { return HeldKeys::default() };
            let labels: Vec<(f32, Label)> = pool
                .within(&heard, f32::INFINITY)
                .filter_map(|n| Some((pool.score(&heard, n), heard.reading_at(n, at)?)))
                .collect();
            let keys = labels.iter().map(|(v, l)| (*v, l.key));
            let held = by_shortfall(keys, pool.best, f32::INFINITY, usize::MAX);
            let mut readings: Vec<(Key, Label)> = Vec::new();
            for (_, label) in &labels {
                if !readings.iter().any(|(k, _)| *k == label.key) {
                    readings.push((label.key, *label));
                }
            }
            let first = labels.first().map(|(_, l)| *l);
            let moment = slices[at].start;
            let near = pool.hypotheses.first().map_or(Vec::new(), |&best| {
                let segments = heard.segments_of(best);
                let distance = |s: f64, e: f64| {
                    if e <= moment {
                        moment - e
                    } else if s >= moment {
                        s - moment
                    } else {
                        0.0
                    }
                };
                segments
                    .iter()
                    .map(|seg| (seg.label.key, distance(seg.start, seg.end)))
                    .filter(|(_, d)| *d <= 32.0)
                    .collect()
            });
            HeldKeys { held, readings, offered, first, near }
        })
        .collect();
    slice_values_by_frame(slices, count, &per_slice)
}
