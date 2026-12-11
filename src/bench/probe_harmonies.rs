//! A probe of what the hypotheses held for a moment differ in: how many of them hear another harmony (a root and
//! a triad) and how many hear the same harmony in another key, in another inversion or with or without its
//! seventh; and, where no reading offered names the expert's harmony, whether any hypothesis held does, and how
//! far below the best.

use super::frames::frame_slices;
use super::offer_pool::OfferPool;
use super::runner::{BenchPiece, EvalConfig, offered_from};
use crate::engine::ruleset::RuleSet;
use crate::engine::search::analyze;
use crate::heard::Heard;
use crate::pitch::pitch_class;
use crate::theory::chord::Quality;
use crate::theory::label::Label;
use rayon::prelude::*;
use std::collections::HashSet;

/// A harmony whatever its key, inversion and seventh: the pitch class of its root and its triad.
type Harmony = (u8, Quality);

/// The gaps, in score, at which the tally of an expert's harmony held but not offered is cut.
const GAPS: [f32; 5] = [1.75, 3.5, 7.0, 14.0, f32::INFINITY];

/// Sums over the labelled frames of the pieces.
#[derive(Clone, Copy, Default, Debug)]
pub struct Tally {
    pub frames: f64,
    /// Hypotheses held for the moment, in the beam and beside it.
    pub hypotheses: f64,
    pub readings: f64,
    pub harmonies: f64,
    pub keys: f64,
    /// Harmonies held within the offer margin of the best.
    pub close_harmonies: f64,
    /// Frames where only one harmony is held.
    pub one_harmony: f64,
    /// Frames where no reading offered names the main expert's harmony.
    pub harmony_missed: f64,
    /// Of those, the frames where a hypothesis held names it, by its gap below the best (see `GAPS`).
    pub held_within: [f64; 5],
}

impl Tally {
    fn add(mut self, other: Tally) -> Tally {
        self.frames += other.frames;
        self.hypotheses += other.hypotheses;
        self.readings += other.readings;
        self.harmonies += other.harmonies;
        self.keys += other.keys;
        self.close_harmonies += other.close_harmonies;
        self.one_harmony += other.one_harmony;
        self.harmony_missed += other.harmony_missed;
        for (sum, value) in self.held_within.iter_mut().zip(other.held_within) {
            *sum += value;
        }
        self
    }
}

pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Tally {
    pieces.par_iter().map(|piece| piece_tally(piece, rules, config)).reduce(Tally::default, Tally::add)
}

fn harmony(label: &Label) -> Harmony {
    (pitch_class(label.root), label.quality.triad().unwrap_or(label.quality))
}

fn piece_tally(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Tally {
    let analysis = analyze(&piece.slices, rules, &config.engine);
    let settled = config.settled();
    let labels = &piece.analyses[0].1;
    let frame_slice = frame_slices(&piece.slices, labels.len());
    let per_slice: Vec<Option<SliceTally>> = (0..piece.slices.len())
        .map(|at| slice_tally(&Heard::at(&analysis, &piece.slices, at, settled.offer_lag), &settled))
        .collect();
    let mut tally = Tally::default();
    for (frame, label) in labels.iter().enumerate() {
        let (Some(label), Some(slice)) = (label, &per_slice[frame_slice[frame]]) else { continue };
        if piece.thin[frame] {
            continue;
        }
        tally.frames += 1.0;
        tally.hypotheses += slice.hypotheses as f64;
        tally.readings += slice.readings as f64;
        tally.harmonies += slice.held.iter().map(|(h, _)| *h).collect::<HashSet<_>>().len() as f64;
        tally.keys += slice.keys as f64;
        let close = slice.held.iter().filter(|(_, gap)| *gap <= config.offer_margin).map(|(h, _)| *h);
        tally.close_harmonies += close.collect::<HashSet<_>>().len() as f64;
        let wanted = harmony(label);
        let distinct: HashSet<Harmony> = slice.held.iter().map(|(h, _)| *h).collect();
        if distinct.len() == 1 {
            tally.one_harmony += 1.0;
        }
        if slice.offered.contains(&wanted) {
            continue;
        }
        tally.harmony_missed += 1.0;
        let gap =
            slice.held.iter().filter(|(h, _)| *h == wanted).map(|(_, gap)| *gap).fold(f32::NAN, f32::min);
        if let Some(index) = GAPS.iter().position(|&limit| gap <= limit) {
            tally.held_within[index] += 1.0;
        }
    }
    tally
}

/// What is held and offered for one slice.
struct SliceTally {
    hypotheses: usize,
    readings: usize,
    keys: usize,
    /// The harmony of each hypothesis held, with its gap below the best.
    held: Vec<(Harmony, f32)>,
    offered: Vec<Harmony>,
}

fn slice_tally(heard: &Heard, config: &EvalConfig) -> Option<SliceTally> {
    let pool = OfferPool::heard(heard)?;
    let read: Vec<(Label, f32)> = pool
        .hypotheses
        .iter()
        .filter_map(|&h| Some((heard.reading_at(h, heard.now())?, pool.best - pool.score(heard, h))))
        .collect();
    let readings: HashSet<Label> = read.iter().map(|(label, _)| *label).collect();
    let keys: HashSet<_> = read.iter().map(|(label, _)| label.key).collect();
    Some(SliceTally {
        hypotheses: read.len(),
        readings: readings.len(),
        keys: keys.len(),
        held: read.iter().map(|(label, gap)| (harmony(label), *gap)).collect(),
        offered: offered_from(heard, &pool, config).iter().map(harmony).collect(),
    })
}

/// Sums over the labelled frames where the first reading offered names the main expert's harmony: how often each
/// way of naming the bass from the notes gives the expert's inversion.
#[derive(Clone, Copy, Default, Debug)]
pub struct FigureTally {
    pub frames: f64,
    /// The first reading's own inversion, decided over its segment by the bass rules.
    pub segment: f64,
    /// Some reading offered of the same harmony.
    pub offered: f64,
    /// The lowest chord member sounding at the moment.
    pub sounding: f64,
    /// The lowest chord member sounding at the onset of the moment's beat.
    pub beat: f64,
    /// The bass the listener holds at the moment (`memory.bass`).
    pub held: f64,
    /// Any of the three read from the notes.
    pub any_of_three: f64,
    /// How many distinct inversions the three name, summed.
    pub named: f64,
    /// How many distinct inversions the readings offered of that harmony name, summed.
    pub offered_named: f64,
}

impl FigureTally {
    fn add(mut self, other: FigureTally) -> FigureTally {
        self.frames += other.frames;
        self.segment += other.segment;
        self.offered += other.offered;
        self.sounding += other.sounding;
        self.beat += other.beat;
        self.held += other.held;
        self.any_of_three += other.any_of_three;
        self.named += other.named;
        self.offered_named += other.offered_named;
        self
    }
}

pub fn probe_figures(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> FigureTally {
    pieces
        .par_iter()
        .map(|piece| piece_figures(piece, rules, config))
        .reduce(FigureTally::default, FigureTally::add)
}

/// The inversions that the first reading's harmony is offered in, and that the notes name, at one slice.
struct SliceFigures {
    harmony: Harmony,
    segment: u8,
    offered: Vec<u8>,
    /// From the notes sounding, the notes at the beat's onset and the bass held.
    read: [Option<u8>; 3],
}

fn piece_figures(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> FigureTally {
    let analysis = analyze(&piece.slices, rules, &config.engine);
    let settled = config.settled();
    let labels = &piece.analyses[0].1;
    let frame_slice = frame_slices(&piece.slices, labels.len());
    let per_slice: Vec<Option<SliceFigures>> = (0..piece.slices.len())
        .map(|at| slice_figures(&Heard::at(&analysis, &piece.slices, at, settled.offer_lag), &settled))
        .collect();
    let mut tally = FigureTally::default();
    for (frame, label) in labels.iter().enumerate() {
        let (Some(label), Some(slice)) = (label, &per_slice[frame_slice[frame]]) else { continue };
        if piece.thin[frame] || slice.harmony != harmony(label) {
            continue;
        }
        let hit = |found: bool| if found { 1.0 } else { 0.0 };
        let is = |read: Option<u8>| read == Some(label.inversion);
        tally.frames += 1.0;
        tally.segment += hit(slice.segment == label.inversion);
        tally.offered += hit(slice.offered.contains(&label.inversion));
        tally.sounding += hit(is(slice.read[0]));
        tally.beat += hit(is(slice.read[1]));
        tally.held += hit(is(slice.read[2]));
        tally.any_of_three += hit(slice.read.iter().any(|&read| is(read)));
        tally.named += slice.read.iter().flatten().collect::<HashSet<_>>().len() as f64;
        tally.offered_named += slice.offered.iter().collect::<HashSet<_>>().len() as f64;
    }
    tally
}

fn slice_figures(heard: &Heard, config: &EvalConfig) -> Option<SliceFigures> {
    let pool = OfferPool::heard(heard)?;
    let offered = offered_from(heard, &pool, config);
    let first = *offered.first()?;
    let (slices, now) = (heard.slices(), heard.now());
    let onset = (0..=now).rev().find(|&i| slices[i].metric_level >= 2).unwrap_or(now);
    let lowest_member = |at: usize| {
        let mut notes: Vec<_> = slices[at].notes.iter().map(|note| (note.midi, note.tpc)).collect();
        notes.sort_by_key(|&(midi, _)| midi);
        notes.into_iter().find_map(|(_, tpc)| member_of(harmony(&first), pitch_class(tpc)))
    };
    let held = heard.bass_memory(now).and_then(|memory| memory.held);
    Some(SliceFigures {
        harmony: harmony(&first),
        segment: first.inversion,
        offered: offered.iter().filter(|l| harmony(l) == harmony(&first)).map(|l| l.inversion).collect(),
        read: [
            lowest_member(now),
            lowest_member(onset),
            held.and_then(|bass| member_of(harmony(&first), pitch_class(bass.tpc))),
        ],
    })
}

/// Returns which member of a harmony, or of a seventh chord on it, a pitch class is: 0 the root, 1 the third,
/// 2 the fifth, 3 a seventh.
fn member_of((root, triad): Harmony, class: u8) -> Option<u8> {
    let fifth = match triad {
        Quality::Diminished => 6,
        Quality::Augmented => 8,
        _ => 7,
    };
    match (class + 12 - root) % 12 {
        0 => Some(0),
        3 | 4 => Some(1),
        interval if interval == fifth => Some(2),
        9 if triad == Quality::Diminished => Some(3),
        10 | 11 => Some(3),
        _ => None,
    }
}
