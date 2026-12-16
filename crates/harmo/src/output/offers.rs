//! The readings offered for a span's first slice, as the bench computes them:
//! the joint list of whole readings, and the keys and chords offered one layer at a time.

use super::analysis::{ReadingOutput, history_for, reading_output};
use super::offer_detail::{DetailOutput, detail_output};
use super::rank_history::{HistoryContext, RankChangeOutput};
use super::remembered::{RememberedOutput, remembered_output};
use crate::engine::finding::Finding;
use crate::engine::history::ReadingHistory;
use crate::engine::model::KeyHypothesisId;
use crate::engine::path::SegmentReading;
use crate::engine::ruleset::RuleSet;
use crate::engine::trace::Contribution;
use crate::heard::Heard;
use crate::offers::added::arpeggio::arpeggiated_bass;
use crate::offers::added::figure::beat_figure;
use crate::offers::added::moment_bass::moment_bass;
use crate::offers::added::parallel_key::parallel_key;
use crate::offers::added::rootless::rootless_spelling;
use crate::offers::added::sixth::subdominant_sixth;
use crate::offers::added::tonicized_key::tonicized_key;
use crate::offers::added::triad::triad_without_seventh;
use crate::offers::beat_figure::triad_of;
use crate::offers::config::OfferConfig;
use crate::offers::layer::ChordName;
use crate::offers::layer::heard::{layer_candidates, layer_offers_heard};
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::{offered_holders, offered_sourced, places_of};
use crate::pitch::tpc_name;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
use serde::Serialize;

/// The settings that decide which readings are offered, as the bench takes them.
#[derive(Serialize)]
pub struct OfferSettings {
    /// The most readings offered in the joint list, and in each layer.
    pub count: usize,
    /// How far below the best score a reading in the joint list may fall.
    pub margin: f32,
    /// How many quarter notes after a slice begins its beam is read for the readings offered at the time.
    pub lag: f64,
    /// How many quarter notes after a slice begins its beam is read for the readings offered once settled,
    /// as the bench judges them.
    pub settled_lag: f64,
    /// The largest shortfall of an offered key.
    pub key_margin: f32,
    /// The largest shortfall of an offered chord.
    pub chord_margin: f32,
    /// How far below the best score another reading marks a span as open to interpretation.
    pub interpretive_margin: f32,
}

impl OfferSettings {
    pub fn of(config: &OfferConfig) -> OfferSettings {
        OfferSettings {
            count: config.offer_count,
            margin: config.offer_margin,
            lag: config.offer_lag,
            settled_lag: config.settled_lag,
            key_margin: config.key_offer_margin,
            chord_margin: config.chord_offer_margin,
            interpretive_margin: config.interpretive_margin,
        }
    }
}

/// The readings offered for one slice.
#[derive(Serialize)]
pub struct OffersOutput {
    /// The slice whose beam offers them: the last one that begins within the lag of the slice.
    pub beam_slice: usize,
    /// Whole readings, best first.
    pub joint: Vec<JointOfferOutput>,
    /// Keys, smallest shortfall first.
    pub keys: Vec<KeyOfferOutput>,
    /// Chords (root, quality and inversion), smallest shortfall first.
    pub chords: Vec<ChordOfferOutput>,
}

#[derive(Serialize)]
pub struct JointOfferOutput {
    pub reading: ReadingOutput,
    /// How far the best hypothesis holding the reading falls below the best of the beam.
    pub score_gap: f32,
    /// Whether the reading is its holder's harmony as heard at the beat, with another bass or seventh than the
    /// holder's own reading; the trace and findings are then those of the holder's reading.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub heard_at_beat: bool,
    /// Whether the reading names another chord or key than its holder hears, as the readings chosen by their
    /// evidence in the notes may: a chord that the notes support named in a key already offered, or a key offered
    /// with the chord of the first reading; the trace and findings are then those of the holder's reading.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub named_by_evidence: bool,
    /// Whether the reading is its holder's harmony as heard over the bass at the moment itself, the lowest note of
    /// the beat so far; the trace and findings are then those of the holder's reading.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bass_at_moment: bool,
    /// Whether the reading is recalled from those offered at the time: the chord in the key in which it was heard
    /// then, or its harmony as heard then at another level of detail; its holder, score gap, trace and findings
    /// are then those of the beam it was offered from.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub recalled: bool,
    /// Whether the reading's holder is a hearing merged away where a new chord began since the moment, offered
    /// at its standing: the score of the hypothesis it was merged into less how much less well it led into the
    /// new chord; its trace and findings are then those of the hearing as it stood when merged.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub merged: bool,
    /// For a reading that is another option or another answer of a reading listed before it, the place of that
    /// reading in the list: an option of an unsettled reading, such as D minor beside D major where the third has
    /// not yet sounded, or another answer to an open question of the reading, such as V in G beside V/V in C
    /// (docs/design/listener-state.md, principles 2 and 3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub same_reading_as: Option<usize>,
    /// The rules behind the segment of that hypothesis that covers the slice.
    pub trace: Vec<Contribution>,
    /// Where that segment begins and ends as heard by then, in quarter notes.
    pub span: (f64, f64),
    /// What the rules that report findings found in that segment.
    pub findings: Vec<Finding>,
    /// The segments of that hypothesis heard by then after that segment, where its chord ends before
    /// the music heard does, each with its reading and findings.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub following: Vec<FollowingOutput>,
    pub rank_history: Vec<RankChangeOutput>,
    /// For a reading held at another level of detail than the beam's, its role relative to the reading ranked first at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<DetailOutput>,
    /// The key that hypothesis held in memory as the segment's chord arrived; none for the piece's first segment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remembered: Option<RememberedOutput>,
}

/// A segment that follows an offered reading's segment in the same hypothesis, as heard by then.
#[derive(Serialize)]
pub struct FollowingOutput {
    pub reading: ReadingOutput,
    pub span: (f64, f64),
    pub findings: Vec<Finding>,
}

#[derive(Serialize)]
pub struct KeyOfferOutput {
    pub key: String,
    /// Whether the key is the parallel key of its holder's, which no hypothesis offered holds, offered where the
    /// notes up to the moment sound a degree of the parallel mode.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub parallel_mode: bool,
    /// Whether the key is the one that its holder's applied chord tonicizes, though no hypothesis offered holds it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tonicized: bool,
    #[serde(flatten)]
    pub holder: HolderOutput,
}

#[derive(Serialize)]
pub struct ChordOfferOutput {
    pub chord: String,
    pub inversion: u8,
    /// Whether the chord is the figure heard at the beat inside a held harmony,
    /// which no hypothesis holds in this figure; its holder then holds the harmony.
    pub heard_at_beat: bool,
    /// Whether the chord is the other spelling of its holder's dominant function, which no hypothesis holds:
    /// the leading-tone triad beside a dominant seventh whose root is silent, or the reverse.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rootless: bool,
    /// Whether the chord is the first-inversion triad over its holder's subdominant bass whose root, a sixth above
    /// that bass, sounds in place of the subdominant's silent fifth, which no hypothesis holds: ii6 beside IV, or
    /// ii°6 or the Neapolitan sixth beside iv.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub subdominant_sixth: bool,
    /// Whether the chord is its holder's seventh chord without the seventh, which is silent at the moment.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub without_seventh: bool,
    /// Whether the chord is its holder's chord with the other of its root and third as the bass, which the bass
    /// arpeggiates.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub arpeggiated_bass: bool,
    /// Whether the chord is its holder's harmony over the bass at the moment itself, the lowest note of the beat so
    /// far.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bass_at_moment: bool,
    /// For a chord that no hypothesis holds in this form, such as a figure heard at the beat, another spelling of the
    /// dominant or a triad without its seventh, the Roman-numeral reading that it makes of its holder's harmony: the
    /// holder's reading in its key with this chord, such as the bass and the seventh heard at the beat, the other
    /// spelling, or the triad without the seventh.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heard_as: Option<ReadingOutput>,
    #[serde(flatten)]
    pub holder: HolderOutput,
}

/// The best hypothesis of the beam holding an offered key or chord.
#[derive(Serialize)]
pub struct HolderOutput {
    /// The best score of the beam minus this hypothesis's score.
    pub shortfall: f32,
    /// This hypothesis's whole reading of the slice.
    pub held_by: ReadingOutput,
    /// The rules behind this hypothesis's segment that covers the slice.
    pub trace: Vec<Contribution>,
    /// For a hypothesis held at another level of detail than the beam's, its role relative to the reading ranked first at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<DetailOutput>,
}

/// What finding and explaining the offered readings of a slice needs.
pub struct OfferContext<'a> {
    /// What has been heard when the readings are offered: the slice offered for, and the music and beams
    /// up to the offer lag after it.
    pub heard: &'a Heard<'a>,
    pub history: &'a HistoryContext<'a>,
    pub histories: &'a [ReadingHistory],
    pub rules: &'a RuleSet,
    pub config: &'a OfferConfig,
}

/// Returns the readings offered for the context's slice, jointly and by layer.
pub fn offers_output(context: &OfferContext) -> OffersOutput {
    OffersOutput {
        beam_slice: context.heard.last(),
        joint: joint_offers(context),
        keys: key_offers(context),
        chords: chord_offers(context),
    }
}

fn joint_offers(context: &OfferContext) -> Vec<JointOfferOutput> {
    let Some(pool) = OfferPool::for_offers(context.heard, context.config) else {
        return vec![];
    };
    // A recalled reading's holder belongs to the beam that offered it at the time, not to the pool.
    let then = context.config.recall_lag.map(|lag| context.heard.earlier(lag));
    let offer = |(hypothesis, label): (KeyHypothesisId, Label)| match &then {
        Some(then) if !pool.hypotheses.contains(&hypothesis) => {
            recalled_offer(context, then, hypothesis, &label)
        }
        _ => labelled_offer(context, (hypothesis, &label), pool.best),
    };
    let offered = offered_sourced(context.heard, &pool, context.config);
    let places = places_of(context.heard, context.config, &offered);
    let first_of = |place: usize| places.iter().position(|&p| p == place);
    let mut joint: Vec<JointOfferOutput> =
        offered.into_iter().map(|(hypothesis, label, _)| offer((hypothesis, label))).collect();
    for (index, offer) in joint.iter_mut().enumerate() {
        offer.same_reading_as = first_of(places[index]).filter(|&first| first != index);
    }
    joint
}

/// Describes a reading recalled from the readings offered at the time, as it was offered then.
fn recalled_offer(
    context: &OfferContext,
    then: &Heard,
    hypothesis: KeyHypothesisId,
    label: &Label,
) -> JointOfferOutput {
    let best = OfferPool::for_offers(then, context.config).map_or(0.0, |pool| pool.best);
    let context = OfferContext { heard: then, ..*context };
    JointOfferOutput { recalled: true, ..labelled_offer(&context, (hypothesis, label), best) }
}

/// Describes the reading of the context's slice by `hypothesis` as an offer, whether or not it is offered,
/// with its score gap below `best`.
pub fn joint_offer(context: &OfferContext, hypothesis: KeyHypothesisId, best: f32) -> JointOfferOutput {
    let label = covering(context, hypothesis).label;
    labelled_offer(context, (hypothesis, &label), best)
}

/// Describes `label`, offered from `hypothesis`, with its score gap below `best`.
fn labelled_offer(
    context: &OfferContext,
    (hypothesis, label): (KeyHypothesisId, &Label),
    best: f32,
) -> JointOfferOutput {
    let heard = context.heard;
    let segment = covering(context, hypothesis);
    let differs = *label != segment.label;
    let held = &segment.label;
    let named_by_evidence =
        differs && (label.key != held.key || label.tonicized != held.tonicized || label.root != held.root);
    let bass_at_moment =
        differs && !named_by_evidence && moment_bass(heard, hypothesis) == Some(ChordName::of(label));
    let pool = OfferPool::for_offers(heard, context.config);
    JointOfferOutput {
        reading: reading_output(label, segment.reading.function.category),
        score_gap: best - pool.as_ref().map_or(heard.score(hypothesis), |p| p.score(heard, hypothesis)),
        heard_at_beat: differs && !named_by_evidence && !bass_at_moment,
        named_by_evidence,
        bass_at_moment,
        recalled: false,
        merged: pool.is_some_and(|p| p.is_merged(hypothesis)),
        same_reading_as: None,
        trace: heard.trace(context.rules, &segment),
        span: (segment.start, segment.end),
        findings: heard.findings(context.rules, &segment),
        following: following(context, hypothesis, &segment),
        rank_history: history_for(context.histories, &segment.reading, context.history),
        detail: detail_output(heard, hypothesis),
        remembered: remembered_output(heard, context.rules, &segment),
    }
}

/// Describes the segments of a hypothesis heard after `segment`.
fn following(
    context: &OfferContext,
    hypothesis: KeyHypothesisId,
    segment: &SegmentReading,
) -> Vec<FollowingOutput> {
    let heard = context.heard;
    let after = heard.segments_of(hypothesis).into_iter().filter(|s| s.start >= segment.end - 1e-6);
    let output = |s: SegmentReading| FollowingOutput {
        reading: reading_output(&s.label, s.reading.function.category),
        span: (s.start, s.end),
        findings: heard.findings(context.rules, &s),
    };
    after.map(output).collect()
}

fn key_offers(context: &OfferContext) -> Vec<KeyOfferOutput> {
    let keys = layer_offers_heard(context.heard, context.config).keys;
    // The search that holds hypotheses by evidence empties its beam where the notes rule out every reading
    // proposed; no key is offered there.
    if keys.is_empty() {
        return Vec::new();
    }
    let pool = OfferPool::for_offers(context.heard, context.config).expect("an offered key has a beam");
    let parallel = parallel_key(context.heard, &pool);
    let applied = tonicized_key(context.heard, &pool);
    let offer = |key: Key| {
        let held = best_holder(context, &|label| label.key == key);
        let parallel_mode = held.is_none() && parallel == Some(key);
        let tonicized = held.is_none() && !parallel_mode && applied == Some(key);
        let first = (parallel_mode || tonicized).then(|| pool.hypotheses[0]);
        let holder = held.or(first).expect("an offered key has a holder");
        let holder = holder_output(context, holder);
        KeyOfferOutput { key: key.name(), parallel_mode, tonicized, holder }
    };
    keys.into_iter().map(offer).collect()
}

fn chord_offers(context: &OfferContext) -> Vec<ChordOfferOutput> {
    let chords = layer_offers_heard(context.heard, context.config).chords;
    let offer = |chord: ChordName| {
        let held = best_holder(context, &|label| ChordName::of(label) == chord);
        let in_harmony =
            |label: &Label| label.root == chord.root && triad_of(label.quality) == triad_of(chord.quality);
        let figured = held.or_else(|| best_holder(context, &in_harmony));
        let rootless = || best_holder(context, &|label| rootless_of(context, label) == Some(chord));
        let rootless = figured.is_none().then(rootless).flatten();
        let sixth = || best_holder(context, &|label| sixth_of(context, label) == Some(chord));
        let sixth = (figured.is_none() && rootless.is_none()).then(sixth).flatten();
        let holder = figured.or(rootless).or(sixth).expect("an offered chord has a holder");
        let is_triad = || {
            let reading = context.heard.reading_at(holder, context.heard.now());
            let triad =
                reading.and_then(|l| triad_without_seventh(&l, &context.heard.slices()[context.heard.now()]));
            triad == Some(chord) && beat_figure(context.heard, holder) != Some(chord)
        };
        let without_seventh = held.is_none() && figured.is_some() && is_triad();
        let is_arpeggio = || {
            arpeggiated_bass(context.heard, holder) == Some(chord)
                && beat_figure(context.heard, holder) != Some(chord)
        };
        let arpeggiated_bass = held.is_none() && figured.is_some() && !without_seventh && is_arpeggio();
        let is_moment_bass = || {
            moment_bass(context.heard, holder) == Some(chord)
                && beat_figure(context.heard, holder) != Some(chord)
        };
        let bass_at_moment =
            held.is_none() && figured.is_some() && !without_seventh && !arpeggiated_bass && is_moment_bass();
        ChordOfferOutput {
            chord: format!("{}{}", tpc_name(chord.root), chord.quality.label()),
            inversion: chord.inversion,
            heard_at_beat: held.is_none()
                && figured.is_some()
                && !without_seventh
                && !arpeggiated_bass
                && !bass_at_moment,
            rootless: rootless.is_some(),
            subdominant_sixth: sixth.is_some(),
            without_seventh,
            arpeggiated_bass,
            bass_at_moment,
            heard_as: held.is_none().then(|| heard_reading(context, holder, chord)),
            holder: holder_output(context, holder),
        }
    };
    chords.into_iter().map(offer).collect()
}

/// Returns the holder's reading of the slice in its key with `chord` as its chord, over the bass that `chord`'s
/// inversion names.
fn heard_reading(context: &OfferContext, holder: KeyHypothesisId, chord: ChordName) -> ReadingOutput {
    let segment = covering(context, holder);
    let named = Chord::new(chord.root, chord.quality);
    let bass = named.members().nth(chord.inversion as usize).unwrap_or(chord.root);
    let label = Label::new(segment.label.key, segment.label.tonicized, named, bass);
    reading_output(&label, segment.reading.function.category)
}

/// Returns the other spelling of a reading's dominant function at the moment, if it has one.
fn rootless_of(context: &OfferContext, label: &Label) -> Option<ChordName> {
    rootless_spelling(label, &context.heard.slices()[context.heard.now()])
}

/// Returns the sixth chord over a reading's subdominant bass at the moment, if it has one.
fn sixth_of(context: &OfferContext, label: &Label) -> Option<ChordName> {
    subdominant_sixth(label, &context.heard.slices()[context.heard.now()])
}

/// Returns the best hypothesis, among those offered by layer, whose reading `holds` accepts, if any.
/// The bench offers a key, or a chord other than a figure heard at the beat, only when some such hypothesis holds it.
fn best_holder(context: &OfferContext, holds: &dyn Fn(&Label) -> bool) -> Option<KeyHypothesisId> {
    let heard = context.heard;
    let (_, candidates) = layer_candidates(heard, context.config).expect("an offered reading has a beam");
    let pool = OfferPool::for_offers(heard, context.config).expect("an offered reading has a beam");
    let score = |hypothesis: KeyHypothesisId| pool.score(heard, hypothesis);
    let is_holder = |&n: &KeyHypothesisId| heard.reading_at(n, heard.now()).is_some_and(|l| holds(&l));
    let best = candidates
        .into_iter()
        .filter(is_holder)
        .reduce(|kept, n| if score(n) > score(kept) { n } else { kept });
    best.or_else(|| whole_holder(context, holds))
}

/// Returns the holder of the first reading offered whole that `holds` accepts, for a key or chord offered by layer
/// because a reading offered whole names it.
fn whole_holder(context: &OfferContext, holds: &dyn Fn(&Label) -> bool) -> Option<KeyHypothesisId> {
    let pool = OfferPool::for_offers(context.heard, context.config)?;
    let offered = offered_holders(context.heard, &pool, context.config);
    offered.into_iter().find(|(_, label)| holds(label)).map(|(holder, _)| holder)
}

/// Describes a hypothesis that holds an offered key or chord.
fn holder_output(context: &OfferContext, holder: KeyHypothesisId) -> HolderOutput {
    let heard = context.heard;
    let (best, _) = layer_candidates(heard, context.config).expect("an offered reading has a beam");
    let pool = OfferPool::for_offers(heard, context.config).expect("an offered reading has a beam");
    let segment = covering(context, holder);
    HolderOutput {
        shortfall: best - pool.score(heard, holder),
        held_by: reading_output(&segment.label, segment.reading.function.category),
        trace: heard.trace(context.rules, &segment),
        detail: detail_output(heard, holder),
    }
}

/// Returns the slice whose beam offers the readings of the context's slice.
fn covering(context: &OfferContext, hypothesis: KeyHypothesisId) -> SegmentReading {
    let heard = context.heard;
    heard.segment_covering(hypothesis, heard.now()).expect("an offering hypothesis covers the slice")
}
