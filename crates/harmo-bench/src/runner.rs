//! Loads benchmark pieces once and evaluates rule sets on them in parallel.

use super::cadence::labels::{CadenceLabels, load_cadence_labels};
use super::cadence::matching::{PieceCadences, count_cadences};
use super::cadence::offered::count_offered;
use super::calibration::{Calibration, calibration};
use super::closure::counts::PieceClosure;
use super::committed_key_counts::{CommittedKeyCounts, committed_key_counts};
use super::equivalence::detail::JudgedReading;
use super::equivalence::{Equivalences, ExpertEquivalents, ExpertView, FrameSounds, Judging};
use super::groundtruth::load_labels;
use super::key_status::counts::{KeyStatusCounts, piece_key_status};
use super::layer::judged::{LayerAlternatives, layer_alternatives};
use super::manifest::{Manifest, ManifestPiece};
use super::metrics::Agreement;
use super::offer::delay::{OfferDelays, offer_delays};
use super::offered::counts::{OfferedCounts, offered_counts};
use super::offered::lists::OfferedLists;
use super::offered::readings::by_reading;
use super::phrase::labels::{load_phrase_ends, load_second_phrase_ends};
use super::phrase::matching::{HeardCadences, PiecePhrases, piece_phrases, second_analyst};
use super::practical::counts::PracticalCounts;
use super::practical::tally::{OfferedVerdict, PieceExperts, practical_counts};
use super::revision_window::revision_window;
use super::search_census::{SearchCensus, take_census};
use super::slice_offers::SliceOffers;
use super::stability::{Stability, StabilitySources, stability};
use super::surface::counts::AnalysisFrames;
use super::surface::fit::SurfaceClass;
use super::surface::split::surface_classes;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::path::segments_of;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::timing::SearchTiming;
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::interpretive_spans::{InterpretiveSpans, interpretive_spans};
use harmo::offers::layer::LayerOffers;
use harmo::offers::offered::closure::hear_offered;
use harmo::offers::offered::holders::offered_at;
use harmo::readers::cadence::reader::cadences_top;
use harmo::readers::phrase::Evidence;
use harmo::readers::phrase::conditions;
use harmo::readers::phrase::listener::{HeardNow, hear_now};
use harmo::readers::phrase::melody::{MelodyNote, melody_of};
use harmo::readers::phrase::reader::{Music, ending_slices_top};
use harmo::score::frames::{FRAME, frame_labels, frame_slices};
use harmo::score::model::Measure;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Reckoning, Slice, slice_score_with};
use harmo::score::thin_texture::thin_frames;
use harmo::theory::label::Label;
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

/// The settings of a benchmark run: what the analysis offers, and how the bench judges it.
#[derive(Clone, Debug)]
pub struct EvalConfig {
    pub offers: OfferConfig,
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
    /// Whether to measure how soon each expert reading is offered (see `offer::delay`).
    pub measure_offer_delays: bool,
    /// Whether to measure how often readings at each score gap match an analyst
    /// (see `calibration`), and how many spans would be marked open at several margins
    /// (see `interpretive_spans`).
    pub measure_calibration: bool,
    /// Whether to detect cadences in the key layer's readings and compare them with the labels
    /// (see `cadence::matching`), and likewise phrase endings (see `phrase::matching`).
    pub measure_cadences: bool,
    /// What to do to each piece before it is analyzed, such as giving a probe rule its expert labels.
    pub before_piece: Option<fn(&BenchPiece)>,
    /// Lists the readings offered once settled, and those that stand for each key and chord offered by layer, in
    /// another order at each moment, given by this seed, so that a test can show that the checks do not depend on
    /// the order (docs/measures.md, "Keeping a change"). `None` keeps the order in which they are offered.
    pub offer_order: Option<u64>,
}

/// The default timing tolerance of the equivalents measure, an eighth note.
/// No source gives a value; it was chosen on `tune`, where the timing credit grows from 1.5% of frames
/// at a sixteenth to 2.8% at an eighth and 4.4% at a quarter: each further frame of reach credits less
/// beyond an eighth, and a quarter note begins to reach whole neighbouring chords.
pub const TIMING_TOLERANCE: f64 = 0.5;

/// The default limit of the level-of-detail equivalence, in quarter notes.
/// No source gives a value; it was chosen on `tune`, where the credit grows by 0.10 points per frame
/// of reach up to a quarter note and much less beyond, and longer brief chords begin to fill whole bars.
pub const DETAIL_LIMIT: f64 = 1.0;

/// The default limit of the pivot equivalence, in quarter notes.
/// No source gives a value; it was chosen on `tune`, where each further quarter note of reach credits
/// less (under 0.005 points beyond eight) and the credit between experts stops growing at eight.
pub const PIVOT_LIMIT: f64 = 8.0;

impl EvalConfig {
    /// Returns the configuration that offers readings as they stand once settled (see `OfferConfig::settled`).
    pub fn settled(&self) -> EvalConfig {
        EvalConfig { offers: self.offers.settled(), ..self.clone() }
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
            offers: OfferConfig::default(),
            timing_tolerance: TIMING_TOLERANCE,
            detail_limit: DETAIL_LIMIT,
            pivot_limit: PIVOT_LIMIT,
            equivalences: Equivalences::ALL,
            measure_offer_delays: false,
            measure_calibration: false,
            measure_cadences: false,
            before_piece: None,
            offer_order: None,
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
    /// Reading what is offered at each moment: the readings whole and one layer at a time, at the time and once
    /// settled, and whether the key is open.
    pub layers: f64,
    /// Judging the readings offered once settled.
    pub settled: f64,
    /// The number of hypotheses that the search kept, over all slices.
    pub hypotheses: usize,
    /// The number of chord hypotheses that the search kept, over all slices.
    pub chord_hypotheses: usize,
    /// What the search held after each slice.
    pub census: SearchCensus,
    /// How many slices the safety stop cut what the search held at, and the most it would have held.
    pub safety_stops: usize,
    pub safety_most_held: usize,
}

/// Loads pieces in parallel, returning the loaded pieces and (piece id, error) pairs for failures.
pub fn load_pieces(
    manifest: &Manifest,
    selected: &[&ManifestPiece],
) -> (Vec<BenchPiece>, Vec<(String, String)>) {
    load_pieces_with(manifest, selected, Reckoning::default())
}

/// Loads pieces as `load_pieces` does, slicing each score as `reckoning` says (`Config::reckoning`).
pub fn load_pieces_with(
    manifest: &Manifest,
    selected: &[&ManifestPiece],
    reckoning: Reckoning,
) -> (Vec<BenchPiece>, Vec<(String, String)>) {
    let load = |p: &&ManifestPiece| load_piece(manifest, p, reckoning).map_err(|e| (p.id.clone(), e));
    let results: Vec<Result<BenchPiece, (String, String)>> = selected.par_iter().map(load).collect();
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

fn load_piece(
    manifest: &Manifest,
    entry: &ManifestPiece,
    reckoning: Reckoning,
) -> Result<BenchPiece, String> {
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
    let slices = slice_score_with(&score, reckoning);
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
    if let Some(before) = config.before_piece {
        before(piece);
    }
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let search = started.elapsed().as_secs_f64();
    let top = top_frames(&analysis, piece);
    let now = now_frames(&analysis, piece, top.len(), config);
    let offering_started = Instant::now();
    let settled = config.settled();
    let slice_offers = SliceOffers::read(&analysis, &piece.slices, (config, &settled), top.len());
    let (slices, count) = (&piece.slices, top.len());
    let offered = slice_values_by_frame(slices, count, &slice_offers.offered);
    let layers = slice_values_by_frame(slices, count, &slice_offers.layers);
    let key_status = slice_values_by_frame(slices, count, &slice_offers.key_status);
    let offering_seconds = offering_started.elapsed().as_secs_f64();
    let settled_started = Instant::now();
    let (offered_settled, offered_lists, settled_verdicts) = settled_counts(
        &analysis,
        piece,
        (
            slice_values_by_frame(slices, count, &slice_offers.offered_settled),
            slice_values_by_frame(slices, count, &slice_offers.offered_settled_places),
        ),
        (config, rules),
    );
    let experts = PieceExperts::new(piece, config);
    let layer_readings = slice_values_by_frame(slices, count, &slice_offers.layer_readings);
    let layer_alternatives = layer_alternatives(&analysis, piece, layer_readings, (&settled, &experts));
    let timing = Timing {
        search,
        layers: offering_seconds,
        settled: settled_started.elapsed().as_secs_f64(),
        search_parts: analysis.timing,
        hypotheses: analysis.layers.key.hypotheses.len(),
        chord_hypotheses: analysis.layers.chord.hypotheses.len(),
        census: take_census(&analysis.layers),
        safety_stops: analysis.safety_stops.len(),
        safety_most_held: analysis.safety_stops.iter().map(|s| s.held).max().unwrap_or(0),
    };
    if !analysis.safety_stops.is_empty() {
        let stops: Vec<String> =
            analysis.safety_stops.iter().map(|s| format!("{} ({} held)", s.slice, s.held)).collect();
        eprintln!("safety stop: {} at slices {}", piece.id, stops.join(", "));
    }
    let offers = AgreementOffers { layers: &layers, settled: &settled_verdicts };
    let agreement = (piece.analyses.len() >= 2).then(|| agreement(piece, &offers, config.judging()));
    let offer_delays = config.measure_offer_delays.then(|| offer_delays(&analysis, piece, config));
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
        key_status: piece_key_status(piece, &now, &key_status, config.offers.interpretive_margin),
        committed_key,
        calibration: config.measure_calibration.then(|| calibration(&analysis, piece, config)),
        interpretive_spans: config
            .measure_calibration
            .then(|| interpretive_spans(&analysis, &piece.slices, &config.offers)),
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
    (offers, places): (Vec<Vec<crate::offered::contexts::Offer>>, Vec<Vec<usize>>),
    (config, rules): (&EvalConfig, &RuleSet),
) -> (OfferedCounts, OfferedLists, Vec<Vec<OfferedVerdict>>) {
    let settled = config.settled();
    let experts = PieceExperts::new(piece, config);
    let verdicts = experts.offered_verdicts(&offers);
    let offered: Vec<Vec<Label>> = offers.iter().map(|at| at.iter().map(|o| o.label).collect()).collect();
    let labelled: Vec<bool> = (0..offered.len()).map(|frame| experts.is_labelled(frame)).collect();
    let counts = offered_counts(&experts, &by_reading(&verdicts, &places), &piece.thin);
    let lists = OfferedLists::new(&offered, &verdicts, &labelled);
    super::offered::sources::write_sources(analysis, piece, (&settled.offers, rules), (&verdicts, &labelled));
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
    let count =
        |cadences: &[harmo::readers::cadence::Cadence]| count_cadences(labels, cadences, &piece.slices);
    let lag = config.offers.offer_lag;
    let moments = Heard::moments(analysis, &piece.slices, lag);
    let moments = moments.map(|heard| heard.with_score(&piece.melody, &piece.measures));
    let top = cadences_top(analysis, &piece.slices, lag);
    let music = Music { slices: &piece.slices, melody: &piece.melody };
    // Where the listener states offer the readings, the phrase endings come from the conditions, which read no
    // weights and have no kinds of evidence to add: every row holds them. Those heard at the time are judged once
    // settled, as the readings offered are.
    let by_conditions = !piece.slices.is_empty()
        && config.offers.offers_by_states(&Heard::at(analysis, &piece.slices, 0, 0.0));
    let evidences: Vec<Evidence> = Evidence::ADDED.iter().map(|&(_, evidence)| evidence).collect();
    let rows = evidences.len();
    let (now, now_endings, top_endings) = if by_conditions {
        let _unscored = harmo::engine::unscored::forbid(true);
        let settled_lag = config.offers.settled_lag;
        let HeardNow { cadences: now, .. } = hear_now(moments, lag, &[]);
        let now_endings =
            conditions::ending_slices_now(Heard::moments(analysis, &piece.slices, settled_lag), lag);
        let top_endings = conditions::ending_slices_top(analysis, &piece.slices, lag);
        (now, vec![now_endings; rows], vec![top_endings; rows])
    } else {
        let HeardNow { cadences: now, endings } = hear_now(moments, lag, &evidences);
        let now_endings: Vec<Vec<usize>> =
            endings.iter().map(|heard| heard.iter().map(|ending| ending.slice).collect()).collect();
        let top_endings =
            evidences.iter().map(|&evidence| ending_slices_top(&music, &top, evidence)).collect();
        (now, now_endings, top_endings)
    };
    let bars = piece.measures.len() as u64;
    let settled = Heard::moments(analysis, &piece.slices, config.offers.settled_lag);
    let hearings =
        hear_offered(settled.map(|heard| heard.with_score(&piece.melody, &piece.measures)), &config.offers);
    let offered = count_offered(&hearings, &piece.slices, labels, piece.phrase_ends.as_deref());
    let cadences =
        PieceCadences { bars, source: labels.map(|l| l.source), now: count(&now), top: count(&top), offered };
    let heard = HeardCadences { now_endings: &now_endings, top_endings: &top_endings, now: &now, top: &top };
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
                        super::offered::lists::dump_shared_miss(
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
        (0..slices.len()).map(|i| offered_at(analysis, slices, i, &config.offers)).collect();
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

pub fn slice_values_by_frame<T: Clone + Default>(slices: &[Slice], count: usize, per_slice: &[T]) -> Vec<T> {
    let value_at = |slice: usize| per_slice.get(slice).cloned().unwrap_or_default();
    frame_slices(slices, count).into_iter().map(value_at).collect()
}

fn now_at(analysis: &Analysis, slices: &[Slice], at: usize, config: &EvalConfig) -> Option<Label> {
    let heard = Heard::at(analysis, slices, at, config.offers.offer_lag);
    heard.reading_at(heard.latest_beam()?.first()?, at)
}
