//! Each rule's total along two paths of a piece, for fitting the rule weights together:
//! the first-ranked reading's path, and the best path
//! that reads as the main expert does wherever the rules can write the expert's label.
//! With a cost, the first path is instead the best when each slice read as the expert reads it is charged,
//! the path a margin-based fit compares with the expert's.
//! The second path comes from a search with the oracle's `full` mode at a large weight,
//! rescored without the oracle, so that both paths are scored by the same rules.

use crate::oracle;
use harmo::engine::path::score::{path_layers, path_of, rule_scores, segment_rule_scores};
use harmo::engine::path::{SegmentReading, segments_of};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::score::frames::FRAME;
use harmo::theory::label::matching::is_exact_match;
use harmo_bench::compare_runs::position::place_of;
use harmo_bench::offered::lists::label_text;
use harmo_bench::runner::{BenchPiece, EvalConfig, hypothesis_frames};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// The rules that score both paths, the rules whose search gives the path compared with the expert's
/// (the base rules, or with a cost for reading as the expert reads), and the rules that find the expert's path.
#[derive(Clone, Copy)]
pub struct FitRules<'a> {
    pub base: &'a RuleSet,
    pub top: &'a RuleSet,
    pub constrained: &'a RuleSet,
}

/// One path's score under the base rules, its frames that match the expert's label, and each rule's total.
#[derive(Clone, Debug, Default, Serialize)]
pub struct PathTotals {
    pub score: f32,
    pub right: usize,
    pub rules: BTreeMap<&'static str, f32>,
}

/// One piece's two paths.
#[derive(Clone, Debug, Serialize)]
pub struct PieceTotals {
    pub piece: String,
    pub sets: Vec<String>,
    /// Frames the main expert labels.
    pub frames: usize,
    /// The compared path's score as the search ranked it, to check the rescoring against.
    pub ranked_score: f32,
    /// The path ranked first at the end, or with `--cost` the best path once reading as the expert costs that much.
    #[serde(rename = "ranked_first")]
    pub top: PathTotals,
    pub expert: PathTotals,
    /// With `--regions`, the stretches where the two paths read the music differently.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<Region>,
}

/// A stretch between two slices where both paths begin a segment, in which they read the music differently:
/// each path's labels there, and each rule's total along the first path less its total along the expert's,
/// counting the segment after the stretch too, whose transition depends on the stretch.
#[derive(Clone, Debug, Serialize)]
pub struct Region {
    pub start: f64,
    pub end: f64,
    pub place: String,
    pub top: Vec<String>,
    pub expert: Vec<String>,
    pub gap: f32,
    pub rules: BTreeMap<&'static str, f32>,
}

pub fn probe(pieces: &[BenchPiece], rules: FitRules, config: &EvalConfig, regions: bool) -> Vec<PieceTotals> {
    pieces.par_iter().map(|piece| probe_piece(piece, rules, config, regions)).collect()
}

fn probe_piece(piece: &BenchPiece, rules: FitRules, config: &EvalConfig, with_regions: bool) -> PieceTotals {
    oracle::install(piece);
    let top = analyze(&piece.slices, rules.top, &config.offers.engine);
    let expert = analyze(&piece.slices, rules.constrained, &config.offers.engine);
    PieceTotals {
        regions: if with_regions { regions(piece, (&top, &expert), rules.base) } else { Vec::new() },
        piece: piece.id.clone(),
        sets: piece.sets.clone(),
        frames: piece.analyses[0].1.iter().flatten().count(),
        ranked_score: top.settled.first().map_or(0.0, |&(_, score)| score),
        top: path_totals(piece, &top, rules.base),
        expert: path_totals(piece, &expert, rules.base),
    }
}

/// Scores the hypothesis ranked first at the end of `analysis` with `rules`, rule by rule.
fn path_totals(piece: &BenchPiece, analysis: &Analysis, rules: &RuleSet) -> PathTotals {
    let Some(&(best, _)) = analysis.settled.first() else { return PathTotals::default() };
    let path = path_of(analysis, &piece.slices, best);
    let layers = path_layers(&path, (&piece.slices, &analysis.layers.pitch));
    let totals = rule_scores((&layers, &piece.slices), rules, &path, (0, path.len()));
    let main = &piece.analyses[0].1;
    let frames = hypothesis_frames(analysis, piece, best, main.len());
    let is_right = |(truth, label): (&Option<_>, &Option<_>)| match (truth, label) {
        (Some(truth), Some(label)) => is_exact_match(label, truth),
        _ => false,
    };
    PathTotals {
        score: totals.values().sum(),
        right: main.iter().zip(&frames).filter(|&pair| is_right(pair)).count(),
        rules: totals,
    }
}

/// One path's segments and each segment's own rule scores.
struct ScoredPath {
    segments: Vec<SegmentReading>,
    scores: Vec<BTreeMap<&'static str, f32>>,
}

fn scored_path(piece: &BenchPiece, analysis: &Analysis, rules: &RuleSet) -> Option<ScoredPath> {
    let &(best, _) = analysis.settled.first()?;
    let path = path_of(analysis, &piece.slices, best);
    let layers = path_layers(&path, (&piece.slices, &analysis.layers.pitch));
    let scores = segment_rule_scores((&layers, &piece.slices), rules, &path);
    Some(ScoredPath { segments: segments_of(analysis, &piece.slices, best), scores })
}

/// Returns the stretches where the two paths differ, between slices where both begin a segment.
fn regions(piece: &BenchPiece, (top, expert): (&Analysis, &Analysis), rules: &RuleSet) -> Vec<Region> {
    let (Some(top), Some(expert)) = (scored_path(piece, top, rules), scored_path(piece, expert, rules))
    else {
        return Vec::new();
    };
    let starts = |path: &ScoredPath| path.segments.iter().map(|s| s.slices.0).collect::<BTreeSet<_>>();
    let mut common: Vec<usize> = starts(&top).intersection(&starts(&expert)).copied().collect();
    common.push(piece.slices.len());
    common.windows(2).filter_map(|window| region(piece, (&top, &expert), (window[0], window[1]))).collect()
}

/// Returns the stretch from slice `from` to `to` if the two paths read it differently.
fn region(
    piece: &BenchPiece,
    (top, expert): (&ScoredPath, &ScoredPath),
    (from, to): (usize, usize),
) -> Option<Region> {
    let within = |path: &ScoredPath| -> Vec<usize> {
        (0..path.segments.len()).filter(|&i| (from..to).contains(&path.segments[i].slices.0)).collect()
    };
    let (a, b) = (within(top), within(expert));
    let labels = |path: &ScoredPath, ids: &[usize]| -> Vec<String> {
        ids.iter().map(|&i| label_text(&path.segments[i].label)).collect()
    };
    let (top_labels, expert_labels) = (labels(top, &a), labels(expert, &b));
    let same_bounds = a.len() == b.len()
        && a.iter().zip(&b).all(|(&i, &j)| top.segments[i].slices == expert.segments[j].slices);
    if same_bounds && top_labels == expert_labels {
        return None;
    }
    let next_of =
        |path: &ScoredPath, ids: &[usize]| ids.last().map(|&i| i + 1).filter(|&i| i < path.segments.len());
    let (next_top, next_expert) = (next_of(top, &a), next_of(expert, &b));
    let is_shared = |(i, j): (usize, usize)| {
        let (s, t) = (&top.segments[i], &expert.segments[j]);
        s.slices == t.slices && s.label == t.label
    };
    let shares_next = next_top.zip(next_expert).is_some_and(is_shared);
    let mut difference: BTreeMap<&'static str, f32> = BTreeMap::new();
    let mut add = |path: &ScoredPath, ids: &[usize], sign: f32| {
        let next = next_of(path, ids).filter(|_| shares_next);
        for &i in ids.iter().chain(next.iter()) {
            for (rule, value) in &path.scores[i] {
                *difference.entry(rule).or_insert(0.0) += sign * value;
            }
        }
    };
    add(top, &a, 1.0);
    add(expert, &b, -1.0);
    difference.retain(|_, v| v.abs() > 1e-4);
    let start = piece.slices[from].start;
    let last = &piece.slices[to - 1];
    Some(Region {
        start,
        end: last.start + last.duration,
        place: place_of(&piece.measures, (start / FRAME).round() as usize).unwrap_or_default(),
        top: top_labels,
        expert: expert_labels,
        gap: difference.values().sum(),
        rules: difference,
    })
}
