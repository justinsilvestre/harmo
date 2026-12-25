//! The analysis document: the favored reading of each chord span, the readings offered for it,
//! and the rules behind each reading.

use super::cadences::held::cadences_held_by_slice;
use super::cadences::{CadenceContext, CadencesOutput, cadences_output};
use super::committed_keys::{CommittedKeyContext, CommittedKeyOutput, committed_keys_output};
use super::held_starts::{HeldStartOutput, held_start_slices};
use super::key::changes::{KeyChangesOutput, key_changes_output};
use super::key::status::{KeyStatusOutput, key_status_output};
use super::moments::{MomentOutput, moments_output};
use super::offered::moments::offered_moments;
use super::offers::{OfferContext, OfferSettings, OffersOutput, offers_output};
use super::phrases::{PhrasesOutput, phrases_output};
use super::revision::{RevisionContext, RevisionOutput, revisions_output};
use super::slices::{SliceOutput, slices_output};
use super::tonicizations::{TonicizationsOutput, tonicizations_output};
use crate::engine::model::Category;
use crate::engine::path::{SegmentReading, settled_segments};
use crate::engine::rule::{Citation, Principle, Rule, Topic};
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::memory::{KINDS, MemoryKind};
use crate::offers::config::OfferConfig;
use crate::offers::interpretive_spans::is_interpretive;
use crate::offers::order::{COMPARISONS, Comparison};
use crate::offers::preferred::rules::{PREFERENCE_RULES, PreferenceRule};
use crate::offers::told::CHORD_START;
use crate::pitch::tpc_name;
use crate::readers::{READERS, Reader, ReaderRule};
use crate::rules::sources::{SOURCES, Source};
use crate::score::model::Score;
use crate::score::slicing::{Slice, measure_at};
use crate::theory::label::Label;
use serde::Serialize;

#[derive(Serialize)]
pub struct AnalysisOutput {
    pub offer_settings: OfferSettings,
    pub sources: &'static [Source],
    pub rules: Vec<RuleInfo>,
    pub segments: Vec<SegmentOutput>,
    pub cadences: CadencesOutput,
    pub phrases: PhrasesOutput,
    /// Where the reading ranked first at the end changes key, each change with its pivot chord or the reason it has none.
    pub key_changes: KeyChangesOutput,
    /// The stretches that turn toward another key for a moment and are heard within the key around them,
    /// in the reading ranked first at the end and in the reading held after each slice.
    pub tonicizations: TonicizationsOutput,
    /// When each slice sounds. Slice indices elsewhere in the document are positions in this list.
    pub slices: Vec<SliceOutput>,
    /// The reading held after each slice, one entry per slice.
    pub moments: Vec<MomentOutput>,
    /// What was offered where a reading held after some slice begins a chord and the reading ranked first at the end does not.
    pub held_starts: Vec<HeldStartOutput>,
    /// The key the listener is committed to and the key that leads at the time, over the piece.
    pub committed_keys: Vec<CommittedKeyOutput>,
}

/// A rule of the catalog: the search's rules, then the cadence detector's,
/// those that find pivot chords and those that tell a tonicization from a change of key,
/// the kinds of memory, which the explanations cite like rules, and last the comparisons that order the readings
/// offered (`offers::order`).
#[derive(Serialize)]
pub struct RuleInfo {
    pub id: &'static str,
    /// Where a search rule is registered in the source, as `file:line`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<&'static str>,
    /// Chord, Key or Function for the search's rules; Cadence, Phrase, Modulation or Tonicization for the readers';
    /// Memory for the kinds of memory; Order for the comparisons.
    pub topic: &'static str,
    pub hooks: Vec<&'static str>,
    pub summary: &'static str,
    pub citations: &'static [Citation],
    /// The rule's reasoning in a teacher's words, for each kind of finding that it explains.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub principles: &'static [Principle],
}

/// Whether a span's reading is settled by the rules or open to interpretation:
/// interpretive when the readings offered for its first slice are more than one.
#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
pub enum Status {
    Determined,
    Interpretive,
}

#[derive(Serialize)]
pub struct SegmentOutput {
    pub start: f64,
    pub end: f64,
    pub measure: String,
    pub reading: ReadingOutput,
    pub status: Status,
    /// The readings offered for the span's first slice at the time, from the states held `offer_lag`
    /// quarter notes after it begins.
    pub offered: OffersOutput,
    /// The readings offered for the span's first slice once settled, from the states held `settled_lag`
    /// quarter notes after it begins, as the bench judges them.
    pub settled: OffersOutput,
    /// Whether the key of the span's first slice is settled or open, from the beam that offers its readings.
    pub key_status: Option<KeyStatusOutput>,
    /// How the listener came round to hearing the span's chord and key so, where it heard them otherwise
    /// when the readings were offered.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<RevisionOutput>,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct ReadingOutput {
    pub key: String,
    pub figure: String,
    pub chord: String,
    pub degree: String,
    pub secondary: Option<String>,
    pub quality: &'static str,
    pub inversion: u8,
    pub root: String,
    pub category: Category,
}

/// Everything needed to describe one segment of the favored hypothesis.
struct Context<'a> {
    score: &'a Score,
    slices: &'a [Slice],
    analysis: &'a Analysis,
    rules: &'a RuleSet,
    config: &'a OfferConfig,
}

/// Describes each span of the hypothesis ranked first at the end,
/// offering readings under the offer settings of `config`.
pub fn build_output(
    score: &Score,
    slices: &[Slice],
    analysis: &Analysis,
    rules: &RuleSet,
    config: &OfferConfig,
) -> AnalysisOutput {
    let context = Context { score, slices, analysis, rules, config };
    let top = settled_segments(analysis, slices);
    let segments = top.iter().map(|s| segment_output(s, &context)).collect();
    let held_starts = held_start_slices(analysis, slices, &top);
    let cadence_context = CadenceContext { score, slices, analysis, config };
    let cadences_held = cadences_held_by_slice(&cadence_context);
    let offered = offered_moments(&cadence_context);
    AnalysisOutput {
        offer_settings: OfferSettings::of(config),
        sources: SOURCES,
        rules: rule_infos(rules),
        segments,
        cadences: cadences_output(&cadence_context, &cadences_held, &offered),
        phrases: phrases_output(&cadence_context, &offered),
        key_changes: key_changes_output(&cadence_context, &offered),
        tonicizations: tonicizations_output(&cadence_context, &offered),
        slices: slices_output(score, slices, analysis),
        moments: moments_output(analysis, slices),
        held_starts: held_starts.into_iter().map(|at| held_start_output(at, &context)).collect(),
        committed_keys: committed_keys_output(&CommittedKeyContext { score, slices, analysis, config }),
    }
}

/// Describes what was offered for the slice `at`, where a held reading begins a chord.
fn held_start_output(at: usize, context: &Context) -> HeldStartOutput {
    let heard = Heard::at(context.analysis, context.slices, at, context.config.offer_lag);
    let offer_context =
        OfferContext { heard: &heard, score: context.score, rules: context.rules, config: context.config };
    let slice = &context.slices[at];
    HeldStartOutput {
        slice: at,
        start: slice.start,
        measure: context.score.measures[slice.measure].number.clone(),
        offered: offers_output(&offer_context),
        settled: settled_offers(&offer_context, context),
        key_status: key_status_output(&offer_context),
    }
}

/// Returns the readings offered for the slice of `offer_context` as they stand once settled, as the bench judges them.
fn settled_offers(offer_context: &OfferContext, context: &Context) -> OffersOutput {
    let config = context.config.settled();
    let at = offer_context.heard.now();
    let heard = Heard::at(context.analysis, context.slices, at, config.offer_lag);
    offers_output(&OfferContext { heard: &heard, config: &config, ..*offer_context })
}

/// Returns the document's account of one span, as `build_output` gives each span of the reading ranked first at the
/// end, for a span of another interpretation.
pub fn segment_document(
    (score, slices): (&Score, &[Slice]),
    (analysis, rules): (&Analysis, &RuleSet),
    config: &OfferConfig,
    segment: &SegmentReading,
) -> SegmentOutput {
    segment_output(segment, &Context { score, slices, analysis, rules, config })
}

fn segment_output(segment: &SegmentReading, context: &Context) -> SegmentOutput {
    let reading = reading_output(&segment.label, segment.reading.function.category);
    let at = segment.slices.0;
    let heard = Heard::at(context.analysis, context.slices, at, context.config.offer_lag);
    let offer_context =
        OfferContext { heard: &heard, score: context.score, rules: context.rules, config: context.config };
    let offered = offers_output(&offer_context);
    let revision_context = RevisionContext {
        score: context.score,
        slices: context.slices,
        analysis: context.analysis,
        rules: context.rules,
    };
    let revisions = revisions_output(&revision_context, segment, offered.beam_slice);
    let is_open = is_interpretive(context.analysis, context.slices, segment, context.config);
    let measures = &context.score.measures;
    SegmentOutput {
        start: segment.start,
        end: segment.end,
        measure: measures[measure_at(measures, segment.start)].number.clone(),
        reading,
        status: if is_open { Status::Interpretive } else { Status::Determined },
        offered,
        settled: settled_offers(&offer_context, context),
        key_status: key_status_output(&offer_context),
        revisions,
    }
}

pub fn reading_output(label: &Label, category: Category) -> ReadingOutput {
    ReadingOutput {
        key: label.key.name(),
        figure: label.figure(),
        chord: format!("{}{}", tpc_name(label.root), label.quality.label()),
        degree: label.degree.label(),
        secondary: label.secondary.map(|d| d.label()),
        quality: label.quality.label(),
        inversion: label.inversion,
        root: tpc_name(label.root),
        category,
    }
}

fn rule_infos(rules: &RuleSet) -> Vec<RuleInfo> {
    let info = |rule: &Rule| RuleInfo {
        id: rule.id,
        location: Some(rule.location),
        topic: topic_name(rule.topic),
        hooks: rule.hook_kinds(),
        summary: rule.summary,
        citations: rule.citations,
        principles: rule.principles,
    };
    let reader_infos = |reader: &Reader| {
        let info = |rule: &ReaderRule| RuleInfo {
            id: rule.id,
            location: None,
            topic: reader.topic,
            hooks: vec![],
            summary: rule.summary,
            citations: rule.citations,
            principles: &[],
        };
        reader.rules.iter().map(info).collect::<Vec<_>>()
    };
    let memory_info = |kind: &MemoryKind| RuleInfo {
        id: kind.id,
        location: None,
        topic: "Memory",
        hooks: vec![],
        summary: kind.summary,
        citations: kind.citations,
        principles: &[],
    };
    let comparison_info = |comparison: &Comparison| RuleInfo {
        id: comparison.id,
        location: None,
        topic: "Order",
        hooks: vec![],
        summary: comparison.summary,
        citations: comparison.citations,
        principles: comparison.principles,
    };
    let preference_info = |rule: &&PreferenceRule| RuleInfo {
        id: rule.id,
        location: None,
        topic: "Preference",
        hooks: vec![],
        summary: rule.summary,
        citations: rule.citations,
        principles: &[],
    };
    let start_info = RuleInfo {
        id: CHORD_START.id,
        location: None,
        topic: "Chord",
        hooks: vec![],
        summary: CHORD_START.summary,
        citations: CHORD_START.citations,
        principles: &[],
    };
    let search = rules.rules.iter().map(info).chain([start_info]);
    let readers = READERS.iter().flat_map(reader_infos);
    let comparisons = COMPARISONS.iter().map(comparison_info);
    let preferences = PREFERENCE_RULES.iter().map(preference_info);
    let memories = KINDS.iter().map(memory_info);
    search.chain(readers).chain(memories).chain(comparisons).chain(preferences).collect()
}

fn topic_name(topic: Topic) -> &'static str {
    match topic {
        Topic::Chord => "Chord",
        Topic::Key => "Key",
        Topic::Function => "Function",
    }
}
