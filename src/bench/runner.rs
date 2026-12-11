//! Loads benchmark pieces once and evaluates rule sets on them in parallel.

use super::cadence_labels::{CadenceLabels, load_cadence_labels};
use super::cadence_match::{PieceCadences, count_cadences};
use super::cadence_offered::count_offered;
use super::calibration::{Calibration, calibration};
use super::closure_counts::PieceClosure;
use super::committed_key_counts::{CommittedKeyCounts, committed_key_counts};
use super::equivalence::{Equivalences, ExpertEquivalents, ExpertView, FrameSounds, Judging};
use super::equivalence_detail::JudgedReading;
use super::frames::{FRAME, frame_labels, frame_slices};
use super::groundtruth::load_labels;
use super::interpretive_spans::{InterpretiveSpans, interpretive_spans};
use super::key_status_counts::{KeyStatusCounts, key_status_frames, piece_key_status};
use super::layer_frames::layer_frames;
use super::layer_judged::{LayerAlternatives, layer_alternatives};
use super::layer_offers::LayerOffers;
use super::manifest::{Manifest, ManifestPiece};
use super::metrics::Agreement;
use super::moment_bass_offers::moment_bass_reading;
use super::offer_beat_figure::{beat_figure_reading, struck_figure_reading};
use super::offer_delay::{OfferDelays, offer_delays};
use super::offer_filter::{Candidate, OfferFilter, is_left_out};
use super::offer_pool::OfferPool;
use super::offer_recalled_chord::recalled_chord_reading;
use super::offer_recalled_key::recalled_key_reading;
use super::offer_related_keys::{KeyHeld, RelatedKeyOffers, places_change_elsewhere};
use super::offer_remembered_bass::remembered_bass_reading;
use super::offered_closure::hear_offered;
use super::offered_counts::{OfferedCounts, offered_counts};
use super::offered_lists::OfferedLists;
use super::phrase_labels::{load_phrase_ends, load_second_phrase_ends};
use super::phrase_match::{HeardCadences, PiecePhrases, piece_phrases, second_analyst};
use super::practical_counts::PracticalCounts;
use super::practical_tally::{OfferedVerdict, PieceExperts, practical_counts};
use super::revision_window::revision_window;
use super::stability::{Stability, StabilitySources, stability};
use super::surface_counts::AnalysisFrames;
use super::surface_fit::SurfaceClass;
use super::surface_split::surface_classes;
use super::thin_texture::thin_frames;
use crate::cadence::reader::cadences_top;
use crate::engine::history::segment_at;
use crate::engine::model::{Function, KeyHypothesisId};
use crate::engine::path::segments_of;
use crate::engine::ranking::Ranking;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::{Analysis, Config, analyze};
use crate::engine::search_timing::SearchTiming;
use crate::heard::Heard;
use crate::phrase::Evidence;
use crate::phrase::listener::{HeardNow, hear_now};
use crate::phrase::melody::{MelodyNote, melody_of};
use crate::phrase::reader::Music;
use crate::score::model::Measure;
use crate::score::musicxml::read_score;
use crate::score::slicing::{Slice, slice_score};
use crate::theory::label::Label;
use rayon::prelude::*;
use serde::Serialize;
use std::time::Instant;

/// A piece ready for evaluation: sliced score plus frame labels from each analyst ("main" first).
pub struct BenchPiece {
    pub id: String,
    pub sets: Vec<String>,
    pub slices: Vec<Slice>,
    pub measures: Vec<Measure>,
    pub analyses: Vec<(String, Vec<Option<Label>>)>,
    /// What sounds at each frame.
    pub sounds: FrameSounds,
    /// What each analysis implies about equivalent labels, in the order of `analyses`.
    pub equivalents: Vec<ExpertEquivalents>,
    /// The piece's labeled cadences or phrase endings, if it has any.
    pub cadence_labels: Option<CadenceLabels>,
    /// The times of the piece's labeled phrase endings, if it has any.
    pub phrase_ends: Option<Vec<f64>>,
    /// The times of the phrase endings that a second analyst marks, if one does.
    pub second_phrase_ends: Option<Vec<f64>>,
    /// The melody whose gaps the phrase reader reads.
    pub melody: Vec<MelodyNote>,
    /// Whether the notes under the main analysis's label spell its chord, at each labelled frame.
    pub surface: Vec<Option<SurfaceClass>>,
    /// Whether the notes around each frame state no chord, so that the verdicts judge it apart.
    pub thin: Vec<bool>,
}

impl BenchPiece {
    /// Returns the main analysis's frame labels, and the second analysis's if the piece has one.
    pub fn analysis_frames(&self) -> AnalysisFrames<'_> {
        (&self.analyses[0].1, self.analyses.get(1).map(|(_, labels)| labels.as_slice()))
    }

    /// Returns the analysis at `index` with what is needed to judge equivalent labels against it.
    pub fn expert_view(&self, index: usize, judging: Judging) -> ExpertView<'_> {
        ExpertView {
            labels: &self.analyses[index].1,
            equivalents: &self.equivalents[index],
            sounds: &self.sounds,
            judging,
        }
    }
}

#[derive(Clone, Debug)]
pub struct EvalConfig {
    pub engine: Config,
    /// At most this many distinct readings are offered...
    pub offer_count: usize,
    /// ...taken from the hypotheses within this score margin of the best.
    pub offer_margin: f32,
    /// Readings are offered as the beam stood this many quarter notes after the moment in question,
    /// modeling a listener who has heard a little further.
    pub offer_lag: f64,
    /// The readings offered are judged, for the figures that decide whether a change is kept,
    /// as the beam stood this many quarter notes after the moment: once they have settled.
    pub settled_lag: f64,
    /// The equivalents measure counts a label
    /// as right when it matches the expert's within this many quarter notes.
    pub timing_tolerance: f64,
    /// The equivalents measure counts a brief chord that embellishes another
    /// as a matter of the level of detail when it lasts at most this many quarter notes.
    pub detail_limit: f64,
    /// The pivot equivalence counts a chord named in the other key of a change of key
    /// when the two readings' changes lie at most this many quarter notes apart.
    pub pivot_limit: f64,
    /// The equivalences that the equivalents measure applies.
    pub equivalences: Equivalences,
    /// Whether to measure how soon each expert reading is offered (see `offer_delay`).
    pub measure_offer_delays: bool,
    /// When keys are offered on their own (see `layer_offers`), the most a key's shortfall may be.
    pub key_offer_margin: f32,
    /// When chords are offered on their own, the most a chord's shortfall may be.
    pub chord_offer_margin: f32,
    /// When numerals are built from the keys and chords offered,
    /// the most their combined shortfall may be.
    pub numeral_offer_margin: f32,
    /// A span is marked open to interpretation when the joint list offered for its first slice,
    /// taken within this margin instead of the offer margin, holds another reading.
    pub interpretive_margin: f32,
    /// Whether to measure how often readings at each score gap match an analyst
    /// (see `calibration`), and how many spans would be marked open at several margins
    /// (see `interpretive_spans`).
    pub measure_calibration: bool,
    /// Whether to detect cadences in the key layer's readings and compare them with the labels
    /// (see `cadence_match`), and likewise phrase endings (see `phrase_match`).
    pub measure_cadences: bool,
    /// Which alternatives are left out of the joint list (see `offer_filter`).
    pub offer_filter: OfferFilter,
    /// Which readings in a closely related key are offered beyond the offer margin (see `offer_related_keys`).
    pub related_key_offers: RelatedKeyOffers,
    /// Where readings are offered once settled, the delay after the moment at which they were first offered,
    /// whose readings of the first reading's chord in another key, or of its harmony at another level of detail,
    /// are recalled (see `offer_recalled_key` and `offer_recalled_chord`).
    pub recall_lag: Option<f64>,
    /// Which offer rules add readings beyond the offer margin, one bit each, in the order of `OFFER_RULES`.
    pub offer_rules: u16,
    /// Where set, the most hearings merged away at a new chord that are offered, at the end of the list, after
    /// the readings held in the beam or beside it and those the offer rules add; where unset, they are ranked
    /// among the held readings by their standing.
    pub merged_offers: Option<usize>,
}

/// The bit of `EvalConfig::offer_rules` that switches the change of key placed at another chord.
pub const PIVOT_RULE: u8 = 2;

/// The offer rules that `EvalConfig::offer_rules` switches, by bit.
pub const OFFER_RULES: [&str; 10] = [
    "related key",
    "figure at the beat",
    "key held near",
    "key at the time",
    "chord at the time",
    "bass struck",
    "root remembered",
    "tonic arrival",
    "bass at the moment",
    "second harmony",
];

/// The default timing tolerance of the equivalents measure, an eighth note.
/// No source gives a value; it was chosen on `tune`, where the timing credit grows from 1.5% of frames
/// at a sixteenth to 2.8% at an eighth and 4.4% at a quarter: each further frame of reach credits less
/// beyond an eighth, and a quarter note begins to reach whole neighbouring chords.
pub const TIMING_TOLERANCE: f64 = 0.5;

/// The default limit of the level-of-detail equivalence, in quarter notes.
/// No source gives a value; it was chosen on `tune`, where the credit grows by 0.10 points per frame
/// of reach up to a quarter note and much less beyond, and longer brief chords begin to fill whole bars.
pub const DETAIL_LIMIT: f64 = 1.0;

/// The default delay, in quarter notes, at which the readings offered are judged once settled: two bars of 4/4.
pub const SETTLED_LAG: f64 = 8.0;

/// The default limit of the pivot equivalence, in quarter notes.
/// No source gives a value; it was chosen on `tune`, where each further quarter note of reach credits
/// less (under 0.005 points beyond eight) and the credit between experts stops growing at eight.
pub const PIVOT_LIMIT: f64 = 8.0;

impl EvalConfig {
    /// Returns the configuration that offers readings as they stand once settled, `settled_lag` quarter notes
    /// after the moment, recalling those offered `offer_lag` quarter notes after it.
    pub fn settled(&self) -> EvalConfig {
        EvalConfig { offer_lag: self.settled_lag, recall_lag: Some(self.offer_lag), ..self.clone() }
    }

    /// Returns how the equivalents measure judges labels, in frames.
    pub fn judging(&self) -> Judging {
        let frames = |quarters: f64| (quarters / FRAME).round() as usize;
        Judging {
            reach: frames(self.timing_tolerance),
            detail_frames: frames(self.detail_limit),
            pivot_frames: frames(self.pivot_limit),
            equivalences: self.equivalences,
            inversion_heard: true,
        }
    }
}

impl Default for EvalConfig {
    fn default() -> EvalConfig {
        EvalConfig {
            engine: Config::default(),
            // The margins were chosen from the calibration on `tune`, as docs/search.md's Settings records:
            // the offer margins at a match rate of 2%, the interpretive margin at 5%.
            // The chord margin was then narrowed from 2.5 to 2.0 to hold the mean number of chords offered
            // when the figure heard at the beat joined them.
            offer_count: 4,
            offer_margin: 1.75,
            offer_lag: 2.0,
            settled_lag: SETTLED_LAG,
            timing_tolerance: TIMING_TOLERANCE,
            detail_limit: DETAIL_LIMIT,
            pivot_limit: PIVOT_LIMIT,
            equivalences: Equivalences::ALL,
            measure_offer_delays: false,
            key_offer_margin: 2.5,
            chord_offer_margin: 2.0,
            numeral_offer_margin: 1.75,
            interpretive_margin: 1.0,
            measure_calibration: false,
            measure_cadences: false,
            offer_filter: OfferFilter::UnheardRootOrSeventhInPlace,
            related_key_offers: RelatedKeyOffers::Tonicization,
            recall_lag: None,
            offer_rules: 0x1ff,
            merged_offers: Some(1),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PieceResult {
    pub id: String,
    pub sets: Vec<String>,
    pub slices: usize,
    pub seconds: f64,
    /// The counts over the frames that two experts both label, where the piece has two analyses.
    pub agreement: Option<Agreement>,
    /// How soon each expert reading was offered, when measured.
    #[serde(skip)]
    pub offer_delays: Option<OfferDelays>,
    /// How far before the end of the piece the hypotheses left at the end part (see `revision_window`),
    /// in quarter notes, or `None` if the search left none.
    pub revision_window: Option<f64>,
    pub stability: Stability,
    /// How often the key held at the moment is open, and how often it is right when open and when settled.
    pub key_status: KeyStatusCounts,
    /// The committed key at the time beside the key at the time of the best hypothesis.
    #[serde(skip)]
    pub committed_key: CommittedKeyCounts,
    /// How often readings at each score gap match the main analyst, when measured.
    #[serde(skip)]
    pub calibration: Option<Calibration>,
    /// How many spans of the reading ranked first at the end would be marked open at each margin, when measured.
    #[serde(skip)]
    pub interpretive_spans: Option<InterpretiveSpans>,
    /// The cadences detected and how they compare with the labels, when measured.
    #[serde(skip)]
    pub cadences: Option<PieceCadences>,
    /// The phrase endings placed and how they compare with the labels, when measured on a piece that has some.
    #[serde(skip)]
    pub phrases: Option<PiecePhrases>,
    /// The counts behind the piece's cadence and phrase figures, when measured.
    #[serde(skip)]
    pub closure: Option<PieceClosure>,
    /// The practical verdicts on the reading ranked first at the end and on the reading at the time.
    pub practical: PracticalCounts,
    /// The practical verdicts on the readings offered once settled (see `EvalConfig::settled_lag`).
    pub offered: OfferedCounts,
    /// The readings offered once settled at each labelled frame, with their verdicts.
    #[serde(skip)]
    pub offered_lists: OfferedLists,
    /// The keys and chords offered by layer once settled, after the first of each, by verdict.
    pub layer_alternatives: LayerAlternatives,
    pub timing: Timing,
}

/// Seconds spent on one piece in each part of its evaluation, and the size of its search.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Timing {
    pub search: f64,
    /// The search divided between the chord layer's work, the key layer's and the work shared by both.
    pub search_parts: SearchTiming,
    /// Offering keys, chords and numerals one layer at a time.
    pub layers: f64,
    /// Offering the readings once settled and judging them.
    pub settled: f64,
    /// The number of hypotheses that the search kept, over all slices.
    pub hypotheses: usize,
    /// The number of chord hypotheses that the search kept, over all slices.
    pub chord_hypotheses: usize,
}

/// Loads pieces in parallel, returning the loaded pieces and (piece id, error) pairs for failures.
pub fn load_pieces(
    manifest: &Manifest,
    selected: &[&ManifestPiece],
) -> (Vec<BenchPiece>, Vec<(String, String)>) {
    let results: Vec<Result<BenchPiece, (String, String)>> =
        selected.par_iter().map(|p| load_piece(manifest, p).map_err(|e| (p.id.clone(), e))).collect();
    let mut pieces = Vec::new();
    let mut errors = Vec::new();
    for result in results {
        match result {
            Ok(piece) => pieces.push(piece),
            Err(error) => errors.push(error),
        }
    }
    (pieces, errors)
}

fn load_piece(manifest: &Manifest, entry: &ManifestPiece) -> Result<BenchPiece, String> {
    let score = read_score(&manifest.root.join(&entry.score))?;
    let mut analyses = Vec::new();
    for (analyst, path) in &entry.analyses {
        let labels = load_labels(&manifest.root.join(path), &score)?;
        analyses.push((analyst.clone(), frame_labels(&labels, score.end())));
    }
    analyses.sort_by_key(|(analyst, _)| analyst != "main");
    if analyses.first().is_none_or(|(analyst, _)| analyst != "main") {
        return Err("no main analysis".into());
    }
    let cadence_labels = load_cadence_labels(&manifest.root, entry, &score)?;
    let phrase_ends = load_phrase_ends(&manifest.root, entry, &score)?;
    let second_phrase_ends = load_second_phrase_ends(&manifest.root, entry, &score)?;
    let slices = slice_score(&score);
    let melody = melody_of(&score);
    let sounds = FrameSounds::new(&slices, &frame_slices(&slices, analyses[0].1.len()));
    let equivalents = analyses.iter().map(|(_, labels)| ExpertEquivalents::new(labels, &sounds)).collect();
    let surface = surface_classes(&slices, &analyses[0].1);
    let thin = thin_frames(&sounds.sounding);
    Ok(BenchPiece {
        id: entry.id.clone(),
        sets: entry.sets.clone(),
        slices,
        measures: score.measures,
        analyses,
        sounds,
        equivalents,
        cadence_labels,
        phrase_ends,
        second_phrase_ends,
        melody,
        surface,
        thin,
    })
}

pub fn evaluate(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<PieceResult> {
    pieces.par_iter().map(|piece| evaluate_piece(piece, rules, config)).collect()
}

pub fn evaluate_piece(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> PieceResult {
    let started = Instant::now();
    super::oracle::install(piece);
    super::expert_context::install(piece);
    let analysis = analyze(&piece.slices, rules, &config.engine);
    let search = started.elapsed().as_secs_f64();
    let top = top_frames(&analysis, piece);
    let offered = offered_frames(&analysis, piece, top.len(), config);
    let now = now_frames(&analysis, piece, top.len(), config);
    let layers_started = Instant::now();
    let settled = config.settled();
    let layers = layer_frames(&analysis, piece, top.len(), &settled);
    let layers_seconds = layers_started.elapsed().as_secs_f64();
    let settled_started = Instant::now();
    let (offered_settled, offered_lists, settled_verdicts) =
        settled_counts(&analysis, piece, top.len(), config);
    let experts = PieceExperts::new(piece, config);
    let layer_alternatives = layer_alternatives(&analysis, piece, top.len(), (&settled, &experts));
    let timing = Timing {
        search,
        layers: layers_seconds,
        settled: settled_started.elapsed().as_secs_f64(),
        search_parts: analysis.timing,
        hypotheses: analysis.layers.key.hypotheses.len(),
        chord_hypotheses: analysis.layers.chord.hypotheses.len(),
    };
    let offers = AgreementOffers { layers: &layers, settled: &settled_verdicts };
    let agreement = (piece.analyses.len() >= 2).then(|| agreement(piece, &offers, config.judging()));
    let offer_delays = config.measure_offer_delays.then(|| offer_delays(&analysis, piece, config));
    let key_status = key_status_frames(&analysis, piece, top.len(), config);
    let sources =
        StabilitySources { expert: &piece.analyses[0].1, now: &now, top: &top, key_status: &key_status };
    let committed_key = committed_key_counts(&analysis, piece, &now, config);
    let stability = Stability {
        committed_key: committed_key.committed[0],
        ..stability(&analysis, piece, &sources, config)
    };
    let (cadences, phrases, closure) = match config.measure_cadences {
        true => piece_cadences(&analysis, piece, config),
        false => (None, None, None),
    };
    PieceResult {
        id: piece.id.clone(),
        sets: piece.sets.clone(),
        slices: piece.slices.len(),
        seconds: started.elapsed().as_secs_f64(),
        agreement,
        offer_delays,
        revision_window: revision_window(&analysis, &piece.slices),
        stability,
        key_status: piece_key_status(piece, &now, &key_status, config.interpretive_margin),
        committed_key,
        calibration: config.measure_calibration.then(|| calibration(&analysis, piece, config)),
        interpretive_spans: config
            .measure_calibration
            .then(|| interpretive_spans(&analysis, &piece.slices, config)),
        cadences,
        phrases,
        closure,
        practical: practical_counts(&analysis, piece, (&top, &offered), config),
        offered: offered_settled,
        offered_lists,
        layer_alternatives,
        timing,
    }
}

/// Judges the readings offered at each frame as the beam stood `EvalConfig::settled_lag` quarter notes later.
/// Also records the readings offered at each labelled frame, with their verdicts, and returns the verdicts.
fn settled_counts(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    config: &EvalConfig,
) -> (OfferedCounts, OfferedLists, Vec<Vec<OfferedVerdict>>) {
    let settled = config.settled();
    let offered = offered_frames(analysis, piece, count, &settled);
    let experts = PieceExperts::new(piece, config);
    let verdicts = experts.offered_verdicts(&offered);
    let labelled: Vec<bool> = (0..offered.len()).map(|frame| experts.is_labelled(frame)).collect();
    let counts = offered_counts(&experts, &verdicts, &piece.thin);
    let lists = OfferedLists::new(&offered, &verdicts, &labelled);
    (counts, lists, verdicts)
}

/// Detects the cadences that the readings offered at each moment hear two bars on, those of the readings held at
/// each moment and those of the reading ranked first at the end, and places phrase endings from them, comparing
/// each with the piece's labels and, where a second analyst marks phrase endings, with that analyst's.
fn piece_cadences(
    analysis: &Analysis,
    piece: &BenchPiece,
    config: &EvalConfig,
) -> (Option<PieceCadences>, Option<PiecePhrases>, Option<PieceClosure>) {
    let labels = piece.cadence_labels.as_ref();
    let count = |cadences: &[crate::cadence::Cadence]| count_cadences(labels, cadences, &piece.slices);
    let moments = Heard::moments(analysis, &piece.slices, config.offer_lag);
    let moments = moments.map(|heard| heard.with_score(&piece.melody, &piece.measures));
    let evidences: Vec<Evidence> = Evidence::ADDED.iter().map(|&(_, evidence)| evidence).collect();
    let HeardNow { cadences: now, endings } = hear_now(moments, config.offer_lag, &evidences);
    let now_endings: Vec<Vec<usize>> =
        endings.iter().map(|heard| heard.iter().map(|ending| ending.slice).collect()).collect();
    let top = cadences_top(analysis, &piece.slices, config.offer_lag);
    let bars = piece.measures.len() as u64;
    let settled = Heard::moments(analysis, &piece.slices, config.settled_lag);
    let hearings =
        hear_offered(settled.map(|heard| heard.with_score(&piece.melody, &piece.measures)), config);
    let offered = count_offered(&hearings, &piece.slices, labels, piece.phrase_ends.as_deref());
    let cadences =
        PieceCadences { bars, source: labels.map(|l| l.source), now: count(&now), top: count(&top), offered };
    let heard = HeardCadences { now_endings: &now_endings, now: &now, top: &top };
    let music = Music { slices: &piece.slices, melody: &piece.melody };
    let phrases = piece.phrase_ends.as_ref().map(|ends| piece_phrases(&music, ends, &heard, bars));
    let second = piece
        .phrase_ends
        .as_ref()
        .zip(piece.second_phrase_ends.as_ref())
        .map(|(first, second)| second_analyst(&music, (first, second), &heard));
    let closure = PieceClosure::of(&cadences, phrases.as_ref(), second);
    (Some(cadences), phrases, Some(closure))
}

/// Returns the label of the hypothesis ranked first at the end at each frame of the piece.
pub fn top_frames(analysis: &Analysis, piece: &BenchPiece) -> Vec<Option<Label>> {
    let count = piece.analyses[0].1.len();
    let top = analysis
        .settled
        .first()
        .map(|&(hypothesis, _)| hypothesis_frames(analysis, piece, hypothesis, count));
    top.unwrap_or_else(|| vec![None; count])
}

pub fn hypothesis_frames(
    analysis: &Analysis,
    piece: &BenchPiece,
    hypothesis: KeyHypothesisId,
    count: usize,
) -> Vec<Option<Label>> {
    let segments = segments_of(analysis, &piece.slices, hypothesis);
    let timed: Vec<_> = segments.iter().map(|s| (s.start, Some(s.label))).collect();
    let mut frames = frame_labels(&timed, count as f64 * FRAME);
    frames.resize(count, None);
    frames
}

/// A label, or none, for each frame of a piece.
/// What is offered at each frame once settled: the readings by layer, and the verdicts on the readings offered.
struct AgreementOffers<'a> {
    layers: &'a [LayerOffers],
    settled: &'a [Vec<OfferedVerdict>],
}

/// Counts, over the frames that each pair of the piece's experts both label, how often both their readings are offered
/// where they differ, how much of their difference each of several equivalences accounts for, and, where the main
/// expert also labels the frame, how often a reading offered once settled keeps what they share.
fn agreement(piece: &BenchPiece, offers: &AgreementOffers, judging: Judging) -> Agreement {
    let layers = offers.layers;
    let is_main_labelled = |frame: usize| piece.analyses[0].1.get(frame).is_some_and(Option::is_some);
    let mut agreement = Agreement::default();
    let count = piece.analyses.len();
    let readings: Vec<JudgedReading> = piece.analyses.iter().map(|(_, l)| JudgedReading::new(l)).collect();
    for (i, j) in (0..count).flat_map(|i| (i + 1..count).map(move |j| (i, j))) {
        let (first, second) = (piece.expert_view(i, judging), piece.expert_view(j, judging));
        let analysts = AnalystPair { views: [&first, &second], readings: [&readings[i], &readings[j]] };
        for frame in 0..layers.len().min(first.labels.len()) {
            if let (Some(a), Some(b)) = (&first.labels[frame], &second.labels[frame]) {
                agreement.frames += 1;
                agreement.layers.add_frame(&layers[frame], (a, b));
                if let Some(verdicts) = offers.settled.get(frame).filter(|_| is_main_labelled(frame)) {
                    agreement.shared.add_frame(verdicts, (a, b));
                    if std::env::var_os("HARMO_SHARED_MISSES").is_some() {
                        super::offered_lists::dump_shared_miss(
                            &piece.id,
                            &piece.measures,
                            (frame, piece.thin.get(frame).copied().unwrap_or(false)),
                            verdicts,
                            (a, b),
                        );
                    }
                }
                agreement
                    .practice
                    .add_frame(|equivalences| analysts.agree(frame, equivalences), judging.equivalences);
            }
        }
    }
    agreement
}

/// Two analyses of a piece, each judged as a reading against the other.
struct AnalystPair<'a> {
    views: [&'a ExpertView<'a>; 2],
    readings: [&'a JudgedReading<'a>; 2],
}

impl AnalystPair<'_> {
    /// Reports whether the two analysts agree at the frame under the given equivalences,
    /// either one's label counting as an equivalent of the other's.
    fn agree(&self, frame: usize, equivalences: Equivalences) -> bool {
        let judged = |view: &ExpertView, reading: &JudgedReading| {
            let view = ExpertView { judging: Judging { equivalences, ..view.judging }, ..*view };
            view.credit_in(reading, frame).is_some()
        };
        judged(self.views[0], self.readings[1]) || judged(self.views[1], self.readings[0])
    }
}

/// Returns, for each frame, the distinct readings of its slice held
/// by the leading hypotheses of the beam a short time later (see `EvalConfig::offer_lag`).
pub fn offered_frames(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    config: &EvalConfig,
) -> Vec<Vec<Label>> {
    let slices = &piece.slices;
    let per_slice: Vec<Vec<Label>> =
        (0..slices.len()).map(|i| offered_at(analysis, slices, i, config)).collect();
    slice_values_by_frame(slices, count, &per_slice)
}

/// Returns, for each frame, the reading of its slice held by the best hypothesis
/// of the beam a short time later (see `EvalConfig::offer_lag`):
/// the reading a listener would hold at that moment.
pub fn now_frames(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    config: &EvalConfig,
) -> Vec<Option<Label>> {
    let slices = &piece.slices;
    let per_slice: Vec<Option<Label>> =
        (0..slices.len()).map(|i| now_at(analysis, slices, i, config)).collect();
    slice_values_by_frame(slices, count, &per_slice)
}

pub(super) fn slice_values_by_frame<T: Clone + Default>(
    slices: &[Slice],
    count: usize,
    per_slice: &[T],
) -> Vec<T> {
    let value_at = |slice: usize| per_slice.get(slice).cloned().unwrap_or_default();
    frame_slices(slices, count).into_iter().map(value_at).collect()
}

/// Returns the beam as it stood `lag` quarter notes after the slice `at` began, best first.
pub fn lagged_beam(analysis: &Analysis, slices: &[Slice], at: usize, lag: f64) -> Option<Ranking<Function>> {
    analysis.layers.key.ranking(lagged_slice(slices, at, lag))
}

pub use crate::heard::lagged_slice;

fn offered_at(analysis: &Analysis, slices: &[Slice], at: usize, config: &EvalConfig) -> Vec<Label> {
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    OfferPool::heard(&heard).map_or(vec![], |pool| offered_from(&heard, &pool, config))
}

/// Returns the distinct readings of the slice heard now that `pool` offers under the offer count and margin.
pub fn offered_from(heard: &Heard, pool: &OfferPool, config: &EvalConfig) -> Vec<Label> {
    offered_holders(heard, pool, config).into_iter().map(|(_, label)| label).collect()
}

/// Where the offered readings are chosen: within the offer margin, up to the offer count, past the offer filter.
pub const OFFER_CODE: &str = concat!(file!(), ":", line!());

/// Returns the readings that `offered_from` gives, best first,
/// each with the best hypothesis of `pool` holding it.
pub fn offered_holders(
    heard: &Heard,
    pool: &OfferPool,
    config: &EvalConfig,
) -> Vec<(KeyHypothesisId, Label)> {
    let mut offered: Vec<(KeyHypothesisId, Label)> = Vec::new();
    // Readings that the offer filter leaves out, which still take up a place in the list.
    let mut held_places: Vec<Label> = Vec::new();
    let (merged_last, held): (Vec<_>, Vec<_>) = pool
        .within(heard, config.offer_margin)
        .partition(|&h| config.merged_offers.is_some() && pool.is_merged(h));
    if super::offer_by_evidence::settings().on {
        let chosen = super::offer_by_evidence::readings_by_evidence(heard, pool, config.offer_margin);
        offered.extend(chosen.into_iter().take(config.offer_count));
    }
    // Where the notes support no reading held, as over a rest or a single line, the scores decide.
    if offered.is_empty() {
        take_within(heard, config, &held, (&mut offered, &mut held_places), config.offer_count);
    }
    let rule = |bit: u8| config.offer_rules & (1 << bit) != 0;
    let related = related_key_reading(heard, pool, config, &offered, false).filter(|_| rule(0));
    let figure = || beat_figure_reading(heard, &offered).filter(|_| config.offer_count >= 2 && rule(1));
    let is_alone = offered.len() == 1;
    let pivot =
        || related_key_reading(heard, pool, config, &offered, true).filter(|_| is_alone && rule(PIVOT_RULE));
    let added = related.or_else(figure).or_else(pivot);
    offered.extend(added);
    if offered.len() == 1 && config.offer_count >= 2 && rule(3) {
        let recalled = recalled_key_reading(heard, config, &offered[0].1);
        offered.extend(recalled);
    }
    // The chord heard at the time goes at the end of any list with room: it adds an acceptable reading behind
    // those offered more often than an unexplained one (unlike the key, which is recalled only beside a lone reading).
    if offered.len() < config.offer_count
        && rule(4)
        && let Some(&(_, first)) = offered.first()
        && let Some(recalled) = recalled_chord_reading(heard, config, &first)
        && !offered.iter().any(|(_, label)| *label == recalled.1)
    {
        offered.push(recalled);
    }
    // The first reading as heard at the beat goes after them, beside other readings, where its bass is struck on
    // the beat: such figures are acceptable more than twice as often as unexplained (round 49).
    if offered.len() < config.offer_count
        && rule(5)
        && let Some(figure) = struck_figure_reading(heard, &offered)
    {
        offered.push(figure);
    }
    // Then the first reading as heard over the bass sounding at the moment: judged blind, such readings were
    // plausible at 23 of 40 judgements and wrong at 7 (round 66).
    if offered.len() < config.offer_count
        && rule(8)
        && let Some(reading) = moment_bass_reading(heard, &offered)
    {
        offered.push(reading);
    }
    // Last, the first reading over the root remembered as the bass below the notes sounding, where it was struck on
    // a strong beat: such readings are acceptable about twice as often as unexplained (round 51).
    if offered.len() < config.offer_count
        && rule(6)
        && let Some(remembered) = remembered_bass_reading(heard, &offered)
    {
        offered.push(remembered);
    }
    // Then the first reading's chord as the tonic of its own key, where the first reading heard the chord before
    // it as applied to this one: the same arrival heard as a change of key (round 61).
    if offered.len() < config.offer_count
        && rule(7)
        && let Some(arrival) = super::offer_tonic_arrival::tonic_arrival_reading(heard, pool, &offered)
    {
        offered.push(arrival);
    }
    // Then, beside other readings, the first reading's chord in another key that its interpretation holds near the
    // moment, as where it stands alone (round 61).
    if offered.len() > 1 && offered.len() < config.offer_count && rule(PIVOT_RULE) {
        let found = related_key_reading(heard, pool, config, &offered, true);
        offered.extend(found.filter(|(_, label)| !offered.iter().any(|(_, seen)| seen == label)));
    }
    if let Some(count) = config.merged_offers {
        let limit = config.offer_count.min(offered.len() + held_places.len() + count);
        take_within(heard, config, &merged_last, (&mut offered, &mut held_places), limit);
    }
    // Trial: a second harmony that the notes at the moment spell better than the first reading's chord.
    if rule(9)
        && config.offer_count >= 2
        && let Some(second) = super::offer_second_harmony::second_harmony_reading(heard, pool, &offered)
    {
        if super::offer_second_harmony::settings().1 {
            offered.insert(1, second);
            offered.truncate(config.offer_count);
        } else if offered.len() < config.offer_count {
            offered.push(second);
        }
    }
    offered
}

/// Adds to `offered` the distinct readings of `hypotheses`, in order, past the offer filter, until the list,
/// with the places of readings the filter leaves out, holds `limit`.
fn take_within(
    heard: &Heard,
    config: &EvalConfig,
    hypotheses: &[KeyHypothesisId],
    (offered, held_places): (&mut Vec<(KeyHypothesisId, Label)>, &mut Vec<Label>),
    limit: usize,
) {
    for &hypothesis in hypotheses {
        if offered.len() + held_places.len() >= limit {
            break;
        }
        let Some(label) = heard.reading_at(hypothesis, heard.now()) else {
            continue;
        };
        let candidate = Candidate { hypothesis, label: &label, at: heard.now() };
        let is_new = !offered.iter().any(|(_, seen)| *seen == label) && !held_places.contains(&label);
        if !is_new {
            continue;
        }
        if is_left_out(heard, config.offer_filter, &candidate, offered) {
            held_places.push(label);
        } else {
            offered.push((hypothesis, label));
        }
    }
}

/// Returns, where no reading but the first is offered within the offer margin, the best-scoring reading of the
/// first reading's chord in a related key that `related_key_offers` admits, whatever its score gap; or, with
/// `pivot`, in another key that the first reading's interpretation holds near the moment (`places_change_elsewhere`):
/// beside other readings, before the moment or in the music heard since; beside the first alone, only a key the
/// music has moved into since the moment, since a key it has left was mostly judged wrong there.
fn related_key_reading(
    heard: &Heard,
    pool: &OfferPool,
    config: &EvalConfig,
    offered: &[(KeyHypothesisId, Label)],
    pivot: bool,
) -> Option<(KeyHypothesisId, Label)> {
    let (first_holder, first) = match offered {
        [only] => only,
        [first, ..] if pivot => first,
        _ => return None,
    };
    if config.offer_count < 2 || config.related_key_offers == RelatedKeyOffers::Off {
        return None;
    }
    let reading =
        |hypothesis: KeyHypothesisId| Some((hypothesis, heard.reading_at(hypothesis, heard.now())?));
    let is_beyond = |n: KeyHypothesisId| pool.best - pool.score(heard, n) > config.offer_margin;
    let beyond = pool.hypotheses.iter().filter(|&&n| is_beyond(n) && !pool.is_merged(n));
    let admits = |(_, label): &(KeyHypothesisId, Label)| {
        if pivot {
            let held = if offered.len() == 1 { KeyHeld::Since } else { KeyHeld::Near };
            places_change_elsewhere(heard, (*first_holder, first), label, held)
        } else {
            config.related_key_offers.admits(label, first)
        }
    };
    beyond.filter_map(|&n| reading(n)).find(admits)
}

fn now_at(analysis: &Analysis, slices: &[Slice], at: usize, config: &EvalConfig) -> Option<Label> {
    let heard = Heard::at(analysis, slices, at, config.offer_lag);
    heard.reading_at(heard.latest_beam()?.first()?, at)
}

/// Returns the label that the hypothesis `hypothesis` gives the slice `at`.
pub fn reading_at(analysis: &Analysis, hypothesis: KeyHypothesisId, at: usize) -> Option<Label> {
    segment_at(analysis, hypothesis, at).map(|segment| segment.label())
}
