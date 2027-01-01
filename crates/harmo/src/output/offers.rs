//! The readings offered for a span's first slice, as the bench computes them:
//! the joint list of whole readings, and the keys and chords offered one layer at a time.

use super::analysis::{ReadingOutput, reading_output};
use super::remembered::{RememberedOutput, remembered_output};
use crate::engine::decision::Reason;
use crate::engine::finding::Finding;
use crate::engine::model::KeyHypothesisId;
use crate::engine::path::SegmentReading;
use crate::engine::ruleset::RuleSet;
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
use crate::offers::evidence::notes::BassHeard;
use crate::offers::layer::ChordName;
use crate::offers::layer::heard::layer_offers_heard;
use crate::offers::offer::pool::tonic_pedal;
use crate::offers::offered::by_states::Given;
use crate::offers::offered::holders::listing;
use crate::offers::order::{Moment, Standing, groups, standings_named};
use crate::offers::preferred::preferred;
use crate::offers::preferred::reasons::Because;
use crate::offers::told::{ToldHistory, alike, start_finding};
use crate::pitch::tpc_name;
use crate::score::model::Score;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
use serde::Serialize;

/// The settings that decide which readings are offered, as the bench takes them.
#[derive(Serialize)]
pub struct OfferSettings {
    /// How many quarter notes after a slice begins its beam is read for the readings offered at the time.
    pub lag: f64,
    /// How many quarter notes after a slice begins its beam is read for the readings offered once settled,
    /// as the bench judges them.
    pub settled_lag: f64,
}

impl OfferSettings {
    pub fn of(config: &OfferConfig) -> OfferSettings {
        OfferSettings { lag: config.offer_lag, settled_lag: config.settled_lag }
    }
}

/// The readings offered for one slice.
#[derive(Serialize)]
pub struct OffersOutput {
    /// The slice whose beam offers them: the last one that begins within the lag of the slice.
    pub beam_slice: usize,
    /// The last slice that must have been heard before they can be given, which the rules that formed the beam may
    /// have listened to past `beam_slice`.
    pub given_slice: usize,
    /// When that slice ends, in quarter notes from the start of the piece.
    pub given_at: f64,
    /// Whole readings, in offer order.
    pub joint: Vec<JointOfferOutput>,
    /// Keys, in offer order.
    pub keys: Vec<KeyOfferOutput>,
    /// Chords (root, quality and inversion), in offer order.
    pub chords: Vec<ChordOfferOutput>,
}

/// A bass that a chord is heard over at a moment where it isn't the lowest note.
#[derive(Serialize)]
pub struct BassElsewhere {
    /// Whether it comes after the moment, as the root of a six-four may.
    pub is_to_come: bool,
    /// Its name, without the octave.
    pub name: String,
    /// Where it was struck or last sounded, in quarter notes from the start of the piece.
    pub onset: f64,
}

#[derive(Serialize)]
pub struct JointOfferOutput {
    pub reading: ReadingOutput,
    /// Whether the reading is its holder's harmony as heard at the beat, with another bass or seventh than the
    /// holder's own reading; the findings are then those of the holder's reading.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub heard_at_beat: bool,
    /// Whether the reading names another chord or key than its holder hears, as the readings chosen by their
    /// evidence in the notes may: a chord that the notes support named in a key already offered, or a key offered
    /// with the chord of the first reading; the findings are then those of the holder's reading.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub named_by_evidence: bool,
    /// Whether the reading is its holder's harmony as heard over the bass at the moment itself, the lowest note of
    /// the beat so far; the findings are then those of the holder's reading.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bass_at_moment: bool,
    /// Whether the reading's chord is heard above a tonic pedal, and so written without inversion though none of its notes is
    /// the bass (`tonic_pedal`; decision 54).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub above_pedal: bool,
    /// The bass over which the reading's chord is heard, where that isn't the lowest note at the moment but one that the chord
    /// had before or comes to have (decisions 52, 55, 67, 68, 72 and 73).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bass_elsewhere: Option<BassElsewhere>,
    /// Where the reading's chord is told to begin (`told::chord_start`), and where the segment of that hypothesis that covers
    /// the slice ends as heard by then, in quarter notes.
    pub span: (f64, f64),
    /// What the rules that report findings found in that segment.
    pub findings: Vec<Finding>,
    /// The segments of that hypothesis heard by then after that segment, where its chord ends before
    /// the music heard does, each with its reading and findings.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub following: Vec<FollowingOutput>,
    /// What the likeliest history of the reading held in memory as its chord arrived (`offers::told`); none where that
    /// chord is the history's first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remembered: Option<RememberedOutput>,
    /// What each comparison that orders the readings offered found in this reading (`offers::order`), in the order
    /// the comparisons decide.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<Standing>,
    /// Its rank among the readings offered, from 1. Readings that no comparison tells apart share a rank, and are
    /// listed within it in the order they were found, which expresses no preference.
    pub rank: usize,
    /// Why it is preferred; none for a reading that is only possible.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred: Option<PreferredOutput>,
}

/// Why a reading offered is preferred (`offers::preferred`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PreferredOutput {
    /// The rule that decided it.
    pub rule: &'static str,
    /// The reason in a few words, and in a sentence.
    pub short: &'static str,
    pub says: String,
    /// The other reading that the sentence names, if it names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<BesideOutput>,
}

/// A reading named beside another.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BesideOutput {
    pub key: String,
    pub figure: String,
}

impl PreferredOutput {
    pub fn of(why: &Because, reading: &Label) -> PreferredOutput {
        let named = |label: Label| BesideOutput { key: label.key.name(), figure: label.figure() };
        PreferredOutput {
            rule: why.rule(),
            short: why.short(),
            says: why.sentence(reading),
            beside: why.beside().map(named),
        }
    }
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

/// The first hypothesis of the beam holding an offered key or chord.
#[derive(Serialize)]
pub struct HolderOutput {
    /// This hypothesis's whole reading of the slice.
    pub held_by: ReadingOutput,
}

/// What finding and explaining the offered readings of a slice needs.
pub struct OfferContext<'a> {
    /// What has been heard when the readings are offered: the slice offered for, and the music and beams
    /// up to the offer lag after it.
    pub heard: &'a Heard<'a>,
    pub score: &'a Score,
    pub rules: &'a RuleSet,
    pub config: &'a OfferConfig,
}

/// Returns the readings offered for the context's slice, jointly and by layer.
pub fn offers_output(context: &OfferContext) -> OffersOutput {
    OffersOutput {
        beam_slice: context.heard.last(),
        given_slice: context.heard.given_through(),
        given_at: context.heard.given_at(),
        joint: joint_offers(context),
        keys: key_offers(context),
        chords: chord_offers(context),
    }
}

fn joint_offers(context: &OfferContext) -> Vec<JointOfferOutput> {
    let Some(listing) = listing(context.heard, context.config) else {
        return vec![];
    };
    let offered = listing.given();
    let moment = Moment::of(context.heard, context.config);
    let labels: Vec<Label> = offered.iter().map(Given::label).collect();
    let from_around: Vec<bool> = offered.iter().map(Given::is_over_bass_around).collect();
    let standings = standings_named(&moment, &labels, &from_around);
    let ranks = groups(&standings);
    let offer = |(given, standing): (&Given, Vec<Standing>)| {
        labelled_offer(context, standing, (&given.givers(), &given.label()))
    };
    let mut offers: Vec<JointOfferOutput> = offered.iter().zip(standings).map(offer).collect();
    for (offer, group) in offers.iter_mut().zip(ranks) {
        offer.rank = group + 1;
    }
    for (offer, bass) in offers.iter_mut().zip(listing.basses_elsewhere()) {
        offer.bass_elsewhere = bass.map(|(how, note)| BassElsewhere {
            is_to_come: matches!(how, BassHeard::ToCome | BassHeard::Entering | BassHeard::Suspended),
            name: tpc_name(note.tpc()),
            onset: context.heard.slices()[note.slice()].start,
        });
    }
    let reasons = preferred(context.heard, offered, context.config);
    for ((offer, given), why) in offers.iter_mut().zip(offered.iter()).zip(reasons) {
        offer.preferred = why.map(|why| PreferredOutput::of(&why, &given.label()));
    }
    offers
}

/// Describes `label`, offered from the first of `givers`; its past is told from the likeliest history of those that hear
/// the moment as the first does (`offers::told`).
fn labelled_offer(
    context: &OfferContext,
    order: Vec<Standing>,
    (givers, label): (&[KeyHypothesisId], &Label),
) -> JointOfferOutput {
    let (heard, hypothesis) = (context.heard, givers[0]);
    let alike = alike(heard, givers);
    let told = ToldHistory::of(heard, &alike);
    let start = told.told_start();
    let segment = covering(context, hypothesis);
    let differs = *label != segment.label;
    let held = &segment.label;
    let named_by_evidence =
        differs && (label.key != held.key || label.tonicized != held.tonicized || label.root != held.root);
    let bass_at_moment =
        differs && !named_by_evidence && moment_bass(heard, hypothesis) == Some(ChordName::of(label));
    let above_pedal = label.inversion == 0 && tonic_pedal::is_under_reading(heard, hypothesis, label);
    JointOfferOutput {
        reading: reading_output(label, segment.reading.function.category),
        heard_at_beat: differs && !named_by_evidence && !bass_at_moment && !above_pedal,
        named_by_evidence,
        bass_at_moment,
        above_pedal,
        bass_elsewhere: None,
        span: (heard.slices()[start].start, segment.end),
        findings: told_findings(context, &segment, start),
        following: following(context, hypothesis, &segment),
        remembered: remembered_output(heard, &told),
        order,
        rank: 1,
        preferred: None,
    }
}

/// Returns what the rules that report findings found in `segment` as told, from `start` on, and where it is told to begin.
fn told_findings(context: &OfferContext, segment: &SegmentReading, start: usize) -> Vec<Finding> {
    let find = |from: usize| {
        let slices = (from, segment.slices.1);
        context.heard.findings(context.rules, &SegmentReading { slices, ..segment.clone() })
    };
    // The bass may sound only in the part of the segment that the start told leaves out.
    let mut findings = Some(find(start)).filter(|found| !found.is_empty());
    let mut findings = findings.take().unwrap_or_else(|| find(segment.slices.0));
    findings.push(start_finding(start));
    findings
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
    let listing = listing(context.heard, context.config).expect("an offered key has a beam");
    let first = listing.pool().first().copied();
    let parallel = first.and_then(|first| parallel_key(context.heard, first));
    let applied = first.and_then(|first| tonicized_key(context.heard, first));
    let offer = |key: Key| {
        let held = best_holder(context, &|label| label.key == key);
        let parallel_mode = held.is_none() && parallel == Some(key);
        let tonicized = held.is_none() && !parallel_mode && applied == Some(key);
        let first = first.filter(|_| parallel_mode || tonicized);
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

/// Returns the first hypothesis of the pool whose reading `holds` accepts, if any, or else the holder of the first
/// reading offered whole that it accepts.
fn best_holder(context: &OfferContext, holds: &dyn Fn(&Label) -> bool) -> Option<KeyHypothesisId> {
    let heard = context.heard;
    let listing = listing(heard, context.config).expect("an offered reading has a pool");
    let is_holder = |n: &KeyHypothesisId| heard.reading_at(*n, heard.now()).is_some_and(|l| holds(&l));
    let first = listing.pool().iter().copied().find(is_holder);
    first.or_else(|| whole_holder(context, holds))
}

/// Returns the holder of the first reading offered whole that `holds` accepts, for a key or chord offered by layer
/// because a reading offered whole names it.
fn whole_holder(context: &OfferContext, holds: &dyn Fn(&Label) -> bool) -> Option<KeyHypothesisId> {
    let listing = listing(context.heard, context.config)?;
    listing.holders().find(|(_, label)| holds(label)).map(|(holder, _)| holder)
}

/// Describes a hypothesis that holds an offered key or chord.
fn holder_output(context: &OfferContext, holder: KeyHypothesisId) -> HolderOutput {
    let segment = covering(context, holder);
    HolderOutput { held_by: reading_output(&segment.label, segment.reading.function.category) }
}

/// Returns the slice whose beam offers the readings of the context's slice.
fn covering(context: &OfferContext, hypothesis: KeyHypothesisId) -> SegmentReading {
    let heard = context.heard;
    heard.segment_covering(hypothesis, heard.now()).expect("an offering hypothesis covers the slice")
}
