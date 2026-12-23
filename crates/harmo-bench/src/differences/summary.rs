//! Finds each piece's differences from the experts in parallel and merges the results by benchmark set, ranked by frames lost.

use super::alternative_kinds::AlternativeTally;
use super::best_offered::{BestOfferedTally, tally_best_offered};
use super::flows::{FlowTally, tally_flows};
use super::key::dependence::{KeyDependence, tally_key_dependence};
use super::key::onset::{OnsetTally, tally_key_onsets};
use super::key::split::tally::{KeySplitTally, tally_key_split};
use super::line::tally::{LineTally, tally_lines};
use super::missed_chord::tally::{MissedTally, tally_missed_chords};
use super::offers_at::OffersAt;
use super::piece::context::PieceContext;
use super::piece::disagreements::tally_disagreements;
use super::piece::errors::{frame_kinds, tally_errors};
use super::surface_tally::{SurfaceTally, tally_surface};
use super::tally::class::ClassTally;
use super::tally::{ErrorTally, KindTally};
use crate::judging_point::{ByPoint, JudgingPoint};
use crate::runner::{BenchPiece, EvalConfig};
use harmo::engine::ruleset::RuleSet;
use rayon::prelude::*;
use serde::Serialize;
use std::collections::BTreeMap;

pub struct PieceDifferences {
    pub id: String,
    pub sets: Vec<String>,
    /// The point at which `alternatives` are judged (`EvalConfig::judged_at`).
    pub judged_at: JudgingPoint,
    pub best_offered: ByPoint<BestOfferedTally>,
    pub alternatives: AlternativeTally,
    pub errors: ErrorTally,
    pub disagreements: BTreeMap<String, ClassTally>,
    pub key_dependence: KeyDependence,
    pub key_onsets: OnsetTally,
    pub missed_chords: MissedTally,
    pub surface: SurfaceTally,
    pub key_split: KeySplitTally,
    pub lines: LineTally,
    pub flows: FlowTally,
}

/// A set's merged differences. Kinds, groups and classes are listed by frames, most first.
#[derive(Clone, Debug, Serialize)]
pub struct SetDifferences {
    pub name: String,
    pub pieces: usize,
    pub frames: u64,
    pub correct: u64,
    /// Frames that the equivalents measure counts as right, exact matches included.
    pub equivalent: u64,
    /// Frames that each equivalence credits but the exact measure does not, by its name.
    pub credits: BTreeMap<String, u64>,
    pub groups: Vec<(String, u64)>,
    pub kinds: Vec<(String, KindTally)>,
    pub bars: u64,
    pub expert_changes: u64,
    pub engine_changes: u64,
    pub disagreements: Vec<(String, ClassTally)>,
    pub key_dependence: KeyDependence,
    /// Music where one pitch class sounds, by texture.
    pub lines: LineTally,
    /// Whether a hypothesis holding the analyst's key survived, on frames with the key wrong.
    /// How soon the analyst's new key is heard where the analyst changes key.
    pub key_onsets: OnsetTally,
    /// Frames under chords that the analyst changes to and the reading ranked first at the end does not hear.
    pub missed_chords: MissedTally,
    /// Accuracy, agreement and error kinds where the notes spell the expert's chord and where they do not.
    pub surface: SurfaceTally,
    /// Key-error frames by kind of key difference, and how much of each is labelling practice.
    pub key_split: KeySplitTally,
    /// What later listening corrects and spoils: the reading held at the moment against the reading ranked first at the end.
    pub flows: FlowTally,
    /// The point at which `alternatives` are judged, and the details of `best_offered` are given.
    #[serde(skip)]
    pub judged_at: JudgingPoint,
    /// The best of the readings offered, as the bench judges them at each judging point.
    #[serde(skip)]
    pub best_offered: ByPoint<BestOfferedTally>,
    /// The alternatives offered, by how each differs from the first reading.
    #[serde(skip)]
    pub alternatives: AlternativeTally,
}

pub fn find_differences(
    pieces: &[BenchPiece],
    rules: &RuleSet,
    config: &EvalConfig,
) -> Vec<PieceDifferences> {
    let compare = |piece: &BenchPiece| {
        let context = PieceContext::new(piece, rules, config);
        let kinds = frame_kinds(&context);
        let offers = ByPoint::from_fn(|point| OffersAt::new(&context, config, point));
        let mut alternatives = AlternativeTally::default();
        offers.at(config.judged_at).labelled_frames().for_each(|(_, frame)| alternatives.add_frame(frame));
        PieceDifferences {
            id: piece.id.clone(),
            sets: piece.sets.clone(),
            judged_at: config.judged_at,
            best_offered: ByPoint::from_fn(|point| tally_best_offered(&context, offers.at(point))),
            alternatives,
            errors: tally_errors(&context),
            disagreements: tally_disagreements(&context, config),
            key_dependence: tally_key_dependence(context.main_frames(), &context.top),
            key_onsets: tally_key_onsets(&context, config),
            missed_chords: tally_missed_chords(&context, &kinds, config),
            surface: tally_surface(&context, &kinds),
            key_split: tally_key_split(&context, &kinds),
            lines: tally_lines(&context, &kinds, config),
            flows: tally_flows(&context, config),
        }
    };
    pieces.par_iter().map(compare).collect()
}

/// Merges the differences of each named set, leaving out sets without pieces.
pub fn summarize(differences: &[PieceDifferences], set_names: &[String]) -> Vec<SetDifferences> {
    set_names.iter().map(|name| summarize_set(differences, name)).filter(|s| s.pieces > 0).collect()
}

fn summarize_set(differences: &[PieceDifferences], name: &str) -> SetDifferences {
    let members: Vec<&PieceDifferences> =
        differences.iter().filter(|d| d.sets.iter().any(|s| s == name)).collect();
    let mut errors = ErrorTally::default();
    let mut disagreements = BTreeMap::new();
    let mut key_dependence = KeyDependence::default();
    let mut key_onsets = OnsetTally::default();
    let mut missed_chords = MissedTally::default();
    let mut surface = SurfaceTally::default();
    let mut key_split = KeySplitTally::default();
    let mut lines = LineTally::default();
    let mut flows = FlowTally::default();
    let mut best_offered: ByPoint<BestOfferedTally> = ByPoint::default();
    let mut alternatives = AlternativeTally::default();
    for member in &members {
        for point in JudgingPoint::ALL {
            best_offered.at_mut(point).merge(member.best_offered.at(point));
        }
        alternatives.merge(&member.alternatives);
        surface.merge(&member.surface);
        key_split.merge(&member.key_split);
        lines.merge(&member.lines);
        flows.merge(&member.flows);
        errors.merge(&member.errors);
        for (class, tally) in &member.disagreements {
            disagreements.entry(class.clone()).or_insert_with(ClassTally::default).merge(tally);
        }
        key_dependence.merge(&member.key_dependence);
        key_onsets.merge(&member.key_onsets);
        missed_chords.merge(&member.missed_chords);
    }
    key_onsets.finish();
    let mut groups: BTreeMap<String, u64> = BTreeMap::new();
    for kind in errors.kinds.values() {
        *groups.entry(kind.group.clone()).or_default() += kind.frames;
    }
    SetDifferences {
        name: name.to_string(),
        pieces: members.len(),
        frames: errors.frames,
        correct: errors.correct,
        equivalent: errors.equivalent,
        credits: errors.credits.clone(),
        groups: ranked(groups, |frames| *frames),
        kinds: ranked(errors.kinds, |t| t.frames),
        bars: errors.bars,
        expert_changes: errors.expert_changes,
        engine_changes: errors.engine_changes,
        disagreements: ranked(disagreements, |t| t.frames),
        key_dependence,
        lines,
        key_onsets,
        missed_chords,
        surface,
        key_split,
        flows,
        judged_at: members.first().map_or(JudgingPoint::End, |member| member.judged_at),
        best_offered,
        alternatives,
    }
}

fn ranked<T>(map: BTreeMap<String, T>, frames: impl Fn(&T) -> u64) -> Vec<(String, T)> {
    let mut entries: Vec<(String, T)> = map.into_iter().collect();
    entries.sort_by_key(|(_, t)| std::cmp::Reverse(frames(t)));
    entries
}
