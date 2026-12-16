//! Draws moments of music for a judge, a fixed number from each group of practical verdicts,
//! so that the automatic verdicts can be checked against a musician's.
//!
//! A moment is one frame. Every frame of a group has the same chance, so a judged sample estimates
//! shares of the music, and the same seed on the same engine draws the same moments.

use crate::differences::piece::errors::describe;
use crate::equivalence::Credit;
use crate::practical::tally::PieceExperts;
use crate::practical::{Category, Kind, Refinements};
use crate::runner::{BenchPiece, EvalConfig, top_frames};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::score::frames::FRAME;
use harmo::score::slicing::measure_at;
use harmo::theory::label::Label;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// The groups a sample is drawn from: the verdicts that are not an expert's own label.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize)]
pub enum Stratum {
    Rewritten,
    DefensibleWhole,
    DefensibleKey,
    DefensibleChord,
    DefensibleKeyAndChord,
    Tendency,
    Unsourced,
    UnexplainedKey,
    UnexplainedChord,
}

pub const STRATA: [Stratum; 9] = [
    Stratum::Rewritten,
    Stratum::DefensibleWhole,
    Stratum::DefensibleKey,
    Stratum::DefensibleChord,
    Stratum::DefensibleKeyAndChord,
    Stratum::Tendency,
    Stratum::Unsourced,
    Stratum::UnexplainedKey,
    Stratum::UnexplainedChord,
];

impl Stratum {
    pub fn name(self) -> &'static str {
        match self {
            Stratum::Rewritten => "written differently",
            Stratum::DefensibleWhole => "defensible: whole label",
            Stratum::DefensibleKey => "defensible: key",
            Stratum::DefensibleChord => "defensible: chord",
            Stratum::DefensibleKeyAndChord => "defensible: key and chord",
            Stratum::Tendency => "tendency",
            Stratum::Unsourced => "unexplained: without a source",
            Stratum::UnexplainedKey => "unexplained: key",
            Stratum::UnexplainedChord => "unexplained: chord",
        }
    }

    /// Returns the group that a kind of verdict is drawn in, or `None` for an expert's own label.
    /// An unexplained key counts as such whatever the chord, and so does a key and a chord that each differ.
    pub fn of(kind: Kind) -> Option<Stratum> {
        Some(match kind {
            Kind::Exact | Kind::SecondExpert => return None,
            Kind::Equivalent | Kind::EquivalentSecond | Kind::KeyRespelled => Stratum::Rewritten,
            Kind::Open => Stratum::DefensibleWhole,
            Kind::KeyPlacement | Kind::KeyTonicization | Kind::KeyRelative => Stratum::DefensibleKey,
            Kind::ChordBass
            | Kind::ChordSeventh
            | Kind::ChordDominant
            | Kind::ChordAddedSixth
            | Kind::ChordImplied => Stratum::DefensibleChord,
            Kind::KeyAndChord => Stratum::DefensibleKeyAndChord,
            Kind::SameChord | Kind::KeyParallel => Stratum::Tendency,
            Kind::Unsourced | Kind::ChordFit => Stratum::Unsourced,
            Kind::UnexplainedKey | Kind::UnexplainedKeyAndChord | Kind::KeyAndChordApart => {
                Stratum::UnexplainedKey
            }
            Kind::UnexplainedChord | Kind::Unread => Stratum::UnexplainedChord,
        })
    }
}

/// A moment drawn for judging.
#[derive(Clone, Debug, Serialize)]
pub struct Place {
    pub name: String,
    pub piece: String,
    /// Quarter notes from the start of the piece.
    pub time: f64,
    pub measure: String,
    /// Each expert's label at the moment, the main expert's first.
    pub experts: Vec<String>,
    /// The first-ranked reading's label at the moment.
    pub engine: String,
    pub stratum: &'static str,
    pub kind: &'static str,
    /// The rule that puts the label in its group: the relation on the whole label that decides its verdict
    /// (as "whole label: seventh"), and otherwise the kind.
    pub rule: String,
    /// The share of the set's labelled frames in the place's stratum, in percent.
    pub stratum_share: f64,
}

/// A moment that the caller names, to be given the first-ranked reading's verdict there.
#[derive(Clone, Debug, Deserialize)]
pub struct Moment {
    pub name: String,
    pub piece: String,
    /// Quarter notes from the start of the piece.
    pub time: f64,
}

/// Returns the first-ranked reading's verdict at each of the moments, in their order,
/// leaving out those whose piece is not loaded or that no expert labels.
/// The stratum of an expert's own label is "right", and no stratum's share is given.
pub fn places_at(
    pieces: &[BenchPiece],
    rules: &RuleSet,
    config: &EvalConfig,
    moments: &[Moment],
) -> Vec<Place> {
    let of_piece = |piece: &BenchPiece| -> Vec<(usize, Place)> {
        let wanted: Vec<(usize, &Moment)> =
            moments.iter().enumerate().filter(|(_, m)| m.piece == piece.id).collect();
        if wanted.is_empty() {
            return vec![];
        }
        let top = top_frames(&analyze(&piece.slices, rules, &config.offers.engine), piece);
        let kinds = PieceExperts::new(piece, config).kinds_of(&top);
        let judged = |&(order, moment): &(usize, &Moment)| {
            let frame = (moment.time / FRAME).round() as usize;
            let kind = kinds.get(frame).copied().flatten()?.any;
            let engine = describe(top[frame].as_ref());
            let candidate =
                Candidate { rank: 0, piece: 0, frame, kind, rule: kind.name().to_string(), engine };
            let stratum = Stratum::of(kind).map_or("right", Stratum::name);
            let named = place(&moment.name, piece, &candidate, (stratum, 0.0));
            Some((order, named))
        };
        wanted.iter().filter_map(judged).collect()
    };
    let mut places: Vec<(usize, Place)> = pieces.par_iter().flat_map_iter(of_piece).collect();
    places.sort_by_key(|(order, _)| *order);
    places.into_iter().map(|(_, place)| place).collect()
}

/// A frame that could be drawn, with the rank that orders the draw.
#[derive(Clone)]
struct Candidate {
    rank: u64,
    piece: usize,
    frame: usize,
    kind: Kind,
    rule: String,
    /// The first-ranked reading's label at the frame.
    engine: String,
}

/// What a sample is drawn from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Draw {
    /// The strata of the first-ranked reading's verdicts.
    Verdicts,
    /// For each refinement tried, the readings offered whose category it would change.
    Trials,
    /// The readings offered after the first, by category. The label to judge is the alternative.
    Alternatives,
}

/// The categories of offered alternatives that are drawn: all but an expert's own label.
const ALTERNATIVES: [(&str, Category); 4] = [
    ("alternative: written differently", Category::Rewritten),
    ("alternative: defensible", Category::Defensible),
    ("alternative: tendency", Category::Tendency),
    ("alternative: unexplained", Category::Unexplained),
];

impl Draw {
    fn groups(self) -> Vec<&'static str> {
        match self {
            Draw::Verdicts => STRATA.iter().map(|stratum| stratum.name()).collect(),
            Draw::Trials => Refinements::TRIED.iter().map(|(name, _)| *name).collect(),
            Draw::Alternatives => ALTERNATIVES.iter().map(|(name, _)| *name).collect(),
        }
    }
}

/// Draws `count` moments from each group, at most one from a piece in each group,
/// and names them in an order that does not depend on their group.
/// In a draw of alternatives, `only` keeps the alternatives of one rule (see `Place::rule`),
/// and the share of a group is then the share of that rule's alternatives in it.
pub fn sample(
    pieces: &[BenchPiece],
    rules: &RuleSet,
    config: &EvalConfig,
    (draw, count, seed): (Draw, usize, u64),
    only: Option<&str>,
) -> Vec<Place> {
    let found: Vec<PieceCandidates> = pieces
        .par_iter()
        .enumerate()
        .map(|(index, piece)| candidates(piece, index, (rules, config), (draw, seed), only))
        .collect();
    let frames: u64 = found.iter().map(|f| f.frames).sum();
    let groups = draw.groups();
    let mut chosen: Vec<(usize, &Candidate)> = Vec::new();
    for group in 0..groups.len() {
        let mut best: Vec<&Candidate> = found.iter().filter_map(|f| f.best[group].as_ref()).collect();
        best.sort_by_key(|candidate| candidate.rank);
        chosen.extend(best.into_iter().take(count).map(|candidate| (group, candidate)));
    }
    chosen.sort_by_key(|(group, candidate)| mix(seed ^ 0x5EED, candidate.rank, *group as u64));
    let share = |group: usize| {
        let in_group: u64 = found.iter().map(|f| f.in_group[group]).sum();
        100.0 * in_group as f64 / frames.max(1) as f64
    };
    let place_of = |(index, &(group, candidate)): (usize, &(usize, &Candidate))| {
        let letter = match draw {
            Draw::Verdicts => "P",
            Draw::Trials => "T",
            Draw::Alternatives => "A",
        };
        let name = format!("{letter}{:03}", index + 1);
        place(&name, &pieces[candidate.piece], candidate, (groups[group], share(group)))
    };
    chosen.iter().enumerate().map(place_of).collect()
}

/// What one piece contributes to the draw.
struct PieceCandidates {
    /// The frames that the main expert labels.
    frames: u64,
    /// The frames, or the readings offered, in each group.
    in_group: Vec<u64>,
    /// The lowest-ranked candidate of each group.
    best: Vec<Option<Candidate>>,
}

fn candidates(
    piece: &BenchPiece,
    index: usize,
    (rules, config): (&RuleSet, &EvalConfig),
    (draw, seed): (Draw, u64),
    only: Option<&str>,
) -> PieceCandidates {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let top = top_frames(&analysis, piece);
    match draw {
        Draw::Alternatives => alternatives(piece, index, (&analysis, top.len()), (config, seed), only),
        Draw::Trials => trials::trials(piece, index, (&analysis, top.len()), (config, seed)),
        Draw::Verdicts => verdicts(piece, index, &top, (config, seed)),
    }
}

/// Returns what a piece contributes to a draw of the first-ranked reading's verdicts.
fn verdicts(
    piece: &BenchPiece,
    index: usize,
    top: &[Option<Label>],
    (config, seed): (&EvalConfig, u64),
) -> PieceCandidates {
    let experts = PieceExperts::new(piece, config);
    let credits = experts.credits_of(top);
    let groups = STRATA.len();
    let mut found = PieceCandidates { frames: 0, in_group: vec![0; groups], best: vec![None; groups] };
    for (frame, kinds) in
        experts.kinds_of(top).into_iter().enumerate().filter_map(|(frame, k)| Some((frame, k?)))
    {
        found.frames += 1;
        if let Some(group) = Stratum::of(kinds.any).map(|stratum| stratum as usize) {
            found.in_group[group] += 1;
            let rank = mix(seed, id_hash(&piece.id), frame as u64);
            if found.best[group].as_ref().is_none_or(|b| rank < b.rank) {
                let (engine, rule) = (describe(top[frame].as_ref()), rule_of(kinds.any, credits[frame]));
                found.best[group] =
                    Some(Candidate { rank, piece: index, frame, kind: kinds.any, rule, engine });
            }
        }
    }
    found
}

/// Returns what a piece contributes to a draw of offered alternatives:
/// every reading offered after the first, at every frame that the main expert labels.
fn alternatives(
    piece: &BenchPiece,
    index: usize,
    (analysis, frames): (&Analysis, usize),
    (config, seed): (&EvalConfig, u64),
    only: Option<&str>,
) -> PieceCandidates {
    let experts = PieceExperts::new(piece, config);
    let offered = crate::slice_offers::offers_by_frame(analysis, &piece.slices, frames, config);
    let credits = experts.offered_credits(&offered);
    let groups = ALTERNATIVES.len();
    let mut found = PieceCandidates { frames: 0, in_group: vec![0; groups], best: vec![None; groups] };
    for (frame, kinds) in experts.offered_kinds(&offered).iter().enumerate() {
        found.frames += experts.is_labelled(frame) as u64;
        for (rank, kind) in kinds.iter().enumerate().skip(1) {
            let Some(group) = ALTERNATIVES.iter().position(|(_, category)| *category == kind.category())
            else {
                continue;
            };
            let rule = rule_of(*kind, credits[frame].get(rank).copied().flatten());
            if only.is_some_and(|only| only != rule) {
                continue;
            }
            found.in_group[group] += 1;
            let rank_hash = mix(seed, id_hash(&piece.id), (frame * 8 + rank) as u64);
            if found.best[group].as_ref().is_none_or(|b| rank_hash < b.rank) {
                let engine = describe(Some(&offered[frame][rank].label));
                found.best[group] =
                    Some(Candidate { rank: rank_hash, piece: index, frame, kind: *kind, rule, engine });
            }
        }
    }
    found
}

/// Names the rule that puts an alternative in its group: for a relation on the whole label, the relation.
fn rule_of(kind: Kind, credit: Option<Credit>) -> String {
    match (kind, credit) {
        (kind, Some(credit)) if kind.is_credited() => format!("whole label: {}", credit.name()),
        _ => kind.name().to_string(),
    }
}

fn place(
    name: &str,
    piece: &BenchPiece,
    candidate: &Candidate,
    (stratum, stratum_share): (&'static str, f64),
) -> Place {
    let time = candidate.frame as f64 * FRAME;
    Place {
        name: name.to_string(),
        piece: piece.id.clone(),
        time,
        measure: piece.measures[measure_at(&piece.measures, time)].number.clone(),
        experts: piece
            .analyses
            .iter()
            .map(|(_, labels)| describe(labels[candidate.frame].as_ref()))
            .collect(),
        engine: candidate.engine.clone(),
        stratum,
        kind: candidate.kind.name(),
        rule: candidate.rule.clone(),
        stratum_share,
    }
}

/// Hashes a piece's id (FNV-1a), so that a piece's rank does not depend on which other pieces are loaded.
fn id_hash(id: &str) -> u64 {
    id.bytes().fold(0xCBF2_9CE4_8422_2325, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0100_0000_01B3))
}

/// Mixes the seed with a piece and a frame into a rank (the SplitMix64 finalizer).
fn mix(seed: u64, piece: u64, frame: u64) -> u64 {
    let mut value = seed ^ piece.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ frame.rotate_left(24);
    for (shift, factor) in [(30, 0xBF58_476D_1CE4_E5B9_u64), (27, 0x94D0_49BB_1331_11EB)] {
        value = (value ^ (value >> shift)).wrapping_mul(factor);
    }
    value ^ (value >> 31)
}

mod trials;
