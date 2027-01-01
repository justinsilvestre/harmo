//! Judges the readings offered at each moment of a piece as they stand at one judging point: whole, by layer, where
//! two experts differ or agree, and by the cadences and phrase endings they hear.

use super::cadence::offered::{OfferedClosure, count_offered};
use super::judging_point::JudgingPoint;
use super::key_changes::{KeyChangeCounts, count_key_changes};
use super::layer::coverage::{LayerCoverage, LayerSummary};
use super::layer::judged::{LayerAlternatives, layer_alternatives};
use super::offered::counts::{OfferedCounts, offered_counts};
use super::offered::lists::{OfferedLists, Standings, dump_missed_views, dump_shared_miss};
use super::offered::order::ExpertRanks;
use super::offered::preferred::PreferredCounts;
use super::offered::readings::by_reading;
use super::offered::sources::write_sources;
use super::practical::tally::{OfferedVerdict, PieceExperts};
use super::runner::{BenchPiece, EvalConfig, slice_values_by_frame};
use super::shared_reading::SharedReading;
use super::slice_offers::PointOffers;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::Analysis;
use harmo::offers::layer::LayerOffers;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};

/// The verdicts on what a piece's readings offer, judged at one point.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct JudgedOffers {
    /// The readings offered, by verdict.
    pub counts: OfferedCounts,
    /// The readings offered at each labelled frame, with their verdicts.
    pub lists: OfferedLists,
    /// How the readings preferred compare with all those offered. Older runs lack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred: Option<PreferredCounts>,
    /// The keys and chords offered by layer, by verdict.
    pub layers: LayerAlternatives,
    /// How often the experts' readings are offered, where the piece has two analyses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub experts: Option<ExpertsOffered>,
    /// The cadences and phrase endings that the readings offered hear, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure: Option<OfferedClosure>,
    /// The key changes that the readings offered hear, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_changes: Option<KeyChangeCounts>,
}

/// How often the readings of two experts are offered, over the frames that both label.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ExpertsOffered {
    /// Where the experts differ, how often both their readings are offered, with each layer offered on its own.
    pub layers: LayerCoverage,
    /// Where the experts give the same reading, how often a reading offered keeps it.
    pub shared: SharedReading,
    /// Where the experts differ and both their readings are offered, the doubtful readings ranked above the lower
    /// of the two. Older runs lack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranks: Option<ExpertRanks>,
}

impl ExpertsOffered {
    pub fn merge(&mut self, other: &ExpertsOffered) {
        if let Some(theirs) = &other.ranks {
            self.ranks.get_or_insert_default().merge(theirs);
        }
        self.layers.merge(&other.layers);
        self.shared.merge(&other.shared);
    }
}

/// The verdicts on what the readings of a set's pieces offer, judged at one point.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SetOffers {
    pub counts: OfferedCounts,
    /// Where two experts differ, how often both their readings are offered, where the set has such frames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<LayerSummary>,
    /// Where two experts give the same reading, how often a reading offered keeps it, where the set has such frames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<SharedReading>,
}

impl SetOffers {
    pub fn of<'a>(pieces: impl Iterator<Item = &'a JudgedOffers>) -> SetOffers {
        let mut counts = OfferedCounts::default();
        let mut experts: Option<ExpertsOffered> = None;
        for piece in pieces {
            counts.merge(&piece.counts);
            if let Some(offered) = &piece.experts {
                experts.get_or_insert_default().merge(offered);
            }
        }
        let (layers, shared) = experts.map(|e| (e.layers.summary(), e.shared)).unzip();
        SetOffers { counts, layers, shared }
    }
}

/// A piece with its analysis, and what it is judged with.
pub struct Judge<'a> {
    pub analysis: &'a Analysis,
    pub piece: &'a BenchPiece,
    pub rules: &'a RuleSet,
    pub config: &'a EvalConfig,
    pub experts: &'a PieceExperts<'a>,
}

impl Judge<'_> {
    /// Judges what is offered at each slice as the readings stand at `point`.
    pub fn judge(&self, point: JudgingPoint, offers: &PointOffers) -> JudgedOffers {
        let (piece, experts) = (self.piece, self.experts);
        let config = point.config(self.config);
        let count = piece.analyses[0].1.len();
        let labels = slice_values_by_frame(&piece.slices, count, &offers.offered);
        let places = slice_values_by_frame(&piece.slices, count, &offers.places);
        let ties = slice_values_by_frame(&piece.slices, count, &offers.ties);
        let preferred = slice_values_by_frame(&piece.slices, count, &offers.preferred);
        let standings = Standings { ties: &ties, preferred: &preferred };
        let verdicts = &offers.verdicts;
        let labelled: Vec<bool> = (0..count).map(|frame| experts.is_labelled(frame)).collect();
        write_sources(self.analysis, piece, (&config.offers, self.rules, point), (verdicts, &labelled));
        let lists = OfferedLists::with_places(&labels, verdicts, (&places, Some(standings)), &labelled);
        JudgedOffers {
            counts: offered_counts(experts, &by_reading(verdicts, &places), &piece.thin),
            layers: layer_alternatives(
                self.analysis,
                piece,
                (&offers.key_verdicts, &offers.chord_verdicts),
                (&config, experts, point),
            ),
            experts: (piece.analyses.len() >= 2).then(|| {
                let layers = slice_values_by_frame(&piece.slices, count, &offers.layers);
                experts_offered(piece, &layers, verdicts, point, &lists)
            }),
            preferred: PreferredCounts::of_lists(&lists, &piece.thin, piece.frames_of_two_experts()),
            lists,
            closure: self.config.measure_cadences.then(|| {
                let (labels, ends) = (piece.cadence_labels.as_ref(), piece.phrase_ends.as_deref());
                count_offered(&offers.hearings, &piece.slices, labels, ends)
            }),
            key_changes: self.config.measure_cadences.then(|| {
                let analyses: Vec<&[Option<Label>]> =
                    piece.analyses.iter().map(|(_, labels)| labels.as_slice()).collect();
                count_key_changes(&offers.key_changes, &piece.slices, &analyses)
            }),
        }
    }
}

/// Counts, over the frames that each pair of the piece's experts both label, how often both their readings are offered
/// where they differ, and, where the main expert also labels the frame, how often a reading offered keeps what they
/// share.
fn experts_offered(
    piece: &BenchPiece,
    layers: &[LayerOffers],
    verdicts: &[Vec<OfferedVerdict>],
    point: JudgingPoint,
    lists: &OfferedLists,
) -> ExpertsOffered {
    let prints_misses = std::env::var_os("HARMO_SHARED_MISSES").is_some();
    let is_main_labelled = |frame: usize| piece.analyses[0].1.get(frame).is_some_and(Option::is_some);
    let mut offered = ExpertsOffered {
        ranks: ExpertRanks::of_lists(lists, piece.frames_of_two_experts()),
        ..ExpertsOffered::default()
    };
    for (frame, labels) in piece.frames_of_two_experts() {
        offered.layers.add_frame(&layers[frame], labels);
        if prints_misses {
            dump_missed_views(&piece.id, &piece.measures, frame, (&layers[frame], point), labels);
        }
        if !is_main_labelled(frame) {
            continue;
        }
        offered.shared.add_frame(&verdicts[frame], labels);
        if prints_misses {
            let thin = piece.thin.get(frame).copied().unwrap_or(false);
            dump_shared_miss(&piece.id, &piece.measures, (frame, thin), (&verdicts[frame], point), labels);
        }
    }
    offered
}
