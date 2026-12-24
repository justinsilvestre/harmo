//! A probe of the cadences that the readings offered at each moment hear, judged at `EvalConfig::judged_at`,
//! against the labels: for each labeled cadence or phrase ending, what the offered readings hear near it and, where none hears a cadence of its
//! type, what the detector found on the reading offered first; and for each cadence offered that matches no label,
//! the chords it read and the analyst's labels around it.

use harmo::engine::model::KeySegment;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::Heard;
use harmo::offers::offered::closure::{OfferedHearing, hear_offered, left_out};
use harmo::readers::Finding;
use harmo::readers::cadence::hearing::hearing_at;
use harmo::readers::cadence::judgment::Judgment;
use harmo::readers::cadence::trace::describe;
use harmo::readers::cadence::{Cadence, CadenceKind};
use harmo::score::frames::FRAME;
use harmo_bench::cadence::labels::CadenceLabel;
use harmo_bench::cadence::matching::CADENCE_TOLERANCE;
use harmo_bench::cadence::offered::distinct_cadences;
use harmo_bench::runner::{BenchPiece, EvalConfig};
use rayon::prelude::*;
use serde::Serialize;

/// One labeled cadence, or one cadence offered that matches no label.
#[derive(Serialize)]
pub struct CadenceSite {
    pub piece: String,
    /// `label` for a labeled cadence or phrase ending, `false` for a cadence offered that matches no label.
    pub site: &'static str,
    pub measure: usize,
    pub time: f64,
    pub metric_level: u8,
    pub label: Option<String>,
    pub label_key: Option<String>,
    /// For a label, the cadence offered within the tolerance that has its type, or else the one heard by the
    /// best-placed reading within the tolerance; for a false site, the cadence offered.
    pub detected: Option<String>,
    pub detected_key: Option<String>,
    /// The place of the best-placed reading offered that hears the detected cadence, 0 for the reading offered first.
    pub rank: Option<usize>,
    /// Every cadence offered within the tolerance of the site: its distance, type and key, and the place of the
    /// best-placed reading that hears it.
    pub offered: Vec<(f64, String, String, usize)>,
    /// The nearest cadence offered to a label, or the nearest label to a false site: its distance and type.
    pub nearest: Option<(f64, String)>,
    /// For a false site, the distance to the nearest phrase ending the analyst marks.
    pub phrase_end_distance: Option<f64>,
    /// For a label, the segment at the label and the two before it, in the reading that hears the detected
    /// cadence or else the reading offered first; for a false site, the chords the cadence read.
    pub chords: Vec<String>,
    /// The analyst's labels at the site and the two distinct labels before it.
    pub expert: Vec<String>,
    /// For a label for which no reading offered hears a cadence of its type, the condition that left out one that some
    /// history hears near it, or else what the detector finds on the reading offered first at the slice nearest the label: the rule that rejected a cadence and what it found, or
    /// `heard` and the cadence it hears there.
    pub rejected: Option<(String, String)>,
    /// For a site with a detection, the melody at its arrival: the time from the melody note sounding there
    /// to the next onset, the note's duration, and the mean time between onsets before it.
    pub melody: Option<(f64, f64, f64)>,
}

/// Returns the sites of every piece with labels.
pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<CadenceSite> {
    pieces
        .par_iter()
        .filter(|p| p.cadence_labels.is_some())
        .flat_map(|p| piece_sites(p, rules, config))
        .collect()
}

/// A cadence offered at a moment, with the place of the best-placed reading offered that hears it and how it hears it.
#[derive(Clone, Copy)]
struct Offer<'a> {
    at: usize,
    cadence: Cadence,
    rank: usize,
    judgment: &'a Judgment,
}

/// What the probe of one piece reads.
struct Probed<'a> {
    piece: &'a BenchPiece,
    analysis: &'a Analysis,
    hearings: &'a [Vec<OfferedHearing>],
    config: &'a EvalConfig,
}

impl Probed<'_> {
    fn time(&self, offer: &Offer) -> f64 {
        self.piece.slices[offer.at].start
    }

    fn heard(&self, at: usize) -> Heard<'_> {
        Heard::at(self.analysis, &self.piece.slices, at, self.config.judged().offers.offer_lag)
    }

    /// What the first hypothesis of the reading offered first at the moment `at` hears there in the history stored of it:
    /// the cadence's judgment, or what rejected one.
    fn hearing(&self, at: usize) -> Option<Result<Judgment, Finding>> {
        let hypothesis = self.hearings[at].first()?.hypothesis;
        Some(hearing_at(&self.heard(at), hypothesis, self.config.offers.offer_lag))
    }

    /// The segment that the reading offered first at the moment `at` reads there, and the two before it, in the history
    /// stored of it.
    fn segments_before(&self, at: usize) -> Vec<KeySegment> {
        let Some(hearing) = self.hearings[at].first() else { return vec![] };
        let heard = self.heard(at);
        let segments: Vec<KeySegment> = heard
            .segments_of(hearing.hypothesis)
            .iter()
            .map(|s| heard.segment(s.hypothesis))
            .take_while(|s| s.heard.start as usize <= at)
            .collect();
        segments[segments.len().saturating_sub(3)..].to_vec()
    }
}

fn piece_sites(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<CadenceSite> {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let moments = Heard::moments(&analysis, &piece.slices, config.judged().offers.offer_lag);
    let hearings = hear_offered(moments.map(|h| h.with_bars(&piece.measures)), &config.offers);
    let probed = Probed { piece, analysis: &analysis, hearings: &hearings, config };
    let offers = offers_of(&hearings);
    let labels = &piece.cadence_labels.as_ref().unwrap().labels;
    let mut sites = Vec::new();
    for label in labels {
        let around: Vec<&Offer> = offers.iter().filter(|o| is_near(probed.time(o), label.time)).collect();
        let has_type = |o: &&&Offer| label.kind.is_none_or(|kind| kind == o.cadence.kind);
        let matched = around.iter().filter(has_type).min_by_key(|o| o.rank).copied();
        let detected = matched.or_else(|| around.iter().min_by_key(|o| o.rank).copied());
        let at = slice_nearest(piece, label.time);
        sites.push(CadenceSite {
            site: "label",
            label: Some(label.kind.map_or("phrase end", |k| k.abbreviation()).into()),
            label_key: label.key.map(|k| k.name()),
            detected: detected.map(|o| o.cadence.kind.abbreviation().into()),
            detected_key: detected.map(|o| o.cadence.key.name()),
            rank: detected.map(|o| o.rank),
            offered: around.iter().map(|o| described(&probed, o, label.time)).collect(),
            nearest: nearest(&probed, &offers, label.time)
                .map(|o| (probed.time(o) - label.time, o.cadence.kind.abbreviation().into())),
            chords: detected.map_or_else(
                || probed.segments_before(at).iter().map(describe).collect(),
                |o| read_chords(o.judgment),
            ),
            rejected: matched
                .is_none()
                .then(|| not_borne_out(&probed, label).or_else(|| rejection(&probed, at)))
                .flatten(),
            ..site_at(piece, label.time)
        });
    }
    let is_explained = |o: &Offer| labels.iter().any(|l| is_near(l.time, probed.time(o)));
    for offer in offers.iter().filter(|o| !is_explained(o)) {
        let time = probed.time(offer);
        let nearest_label =
            labels.iter().min_by(|a, b| (a.time - time).abs().total_cmp(&(b.time - time).abs()));
        sites.push(CadenceSite {
            site: "false",
            detected: Some(offer.cadence.kind.abbreviation().into()),
            detected_key: Some(offer.cadence.key.name()),
            rank: Some(offer.rank),
            offered: vec![described(&probed, offer, time)],
            nearest: nearest_label
                .map(|l| (l.time - time, l.kind.map_or("phrase end", CadenceKind::abbreviation).into())),
            phrase_end_distance: piece.phrase_ends.as_ref().and_then(|ends| {
                ends.iter().map(|end| end - time).min_by(|a, b| a.abs().total_cmp(&b.abs()))
            }),
            chords: read_chords(offer.judgment),
            ..site_at(piece, time)
        });
    }
    sites
}

fn is_near(a: f64, b: f64) -> bool {
    (a - b).abs() <= CADENCE_TOLERANCE + 1e-6
}

/// Every distinct cadence offered at each moment, with the place of the best-placed reading that hears it.
fn offers_of<'a>(hearings: &'a [Vec<OfferedHearing>]) -> Vec<Offer<'a>> {
    let mut offers = Vec::new();
    for (at, heard) in hearings.iter().enumerate() {
        for cadence in distinct_cadences(heard) {
            let heard_by = |h: &'a OfferedHearing| h.cadences.iter().find(|c| c.cadence == cadence);
            let first = heard.iter().enumerate().find_map(|(rank, h)| Some((rank, heard_by(h)?)));
            let (rank, judgment) = first.expect("heard by some reading");
            offers.push(Offer { at, cadence, rank, judgment: &judgment.judgment });
        }
    }
    offers
}

fn described(probed: &Probed, offer: &Offer, from: f64) -> (f64, String, String, usize) {
    let kind = offer.cadence.kind.abbreviation().to_string();
    (probed.time(offer) - from, kind, offer.cadence.key.name(), offer.rank)
}

/// The cadence offered nearest `time`, the best-placed first among those equally near.
fn nearest<'a>(probed: &Probed, offers: &'a [Offer<'a>], time: f64) -> Option<&'a Offer<'a>> {
    let distance = |o: &Offer| (probed.time(o) - time).abs();
    offers.iter().min_by(|a, b| distance(a).total_cmp(&distance(b)).then(a.rank.cmp(&b.rank)))
}

/// The slice that begins nearest `time`.
fn slice_nearest(piece: &BenchPiece, time: f64) -> usize {
    let distance = |at: usize| (piece.slices[at].start - time).abs();
    (0..piece.slices.len()).min_by(|&a, &b| distance(a).total_cmp(&distance(b))).unwrap_or(0)
}

/// For an authentic cadence labeled, the condition that left out a cadence of its type that some history of a reading
/// offered hears near it, and what it found.
fn not_borne_out(probed: &Probed, label: &CadenceLabel) -> Option<(String, String)> {
    let slices = &probed.piece.slices;
    let near = (0..slices.len()).filter(|&at| is_near(slices[at].start, label.time));
    let mut left = near.flat_map(|at| left_out(&probed.heard(at), &probed.config.offers));
    let (_, why) = left.find(|(cadence, _)| label.kind == Some(cadence.kind))?;
    Some((why.rule.into(), why.found))
}

/// What the detector finds on the reading offered first at the moment `at`: the rule that rejected a cadence and
/// what it found, or the cadence it hears.
fn rejection(probed: &Probed, at: usize) -> Option<(String, String)> {
    match probed.hearing(at)? {
        Ok(judgment) => {
            Some(("heard".into(), format!("a {} in {}", judgment.kind.abbreviation(), judgment.key.name())))
        }
        Err(finding) => Some((finding.rule.into(), finding.found)),
    }
}

fn site_at(piece: &BenchPiece, time: f64) -> CadenceSite {
    let slice = piece.slices.partition_point(|s| s.start <= time + 1e-6).saturating_sub(1);
    CadenceSite {
        piece: piece.id.clone(),
        site: "",
        measure: piece.slices[slice].measure,
        time,
        metric_level: piece.slices[slice].metric_level,
        label: None,
        label_key: None,
        detected: None,
        detected_key: None,
        rank: None,
        offered: vec![],
        nearest: None,
        phrase_end_distance: None,
        chords: vec![],
        expert: expert_labels(piece, time),
        rejected: None,
        melody: melody_at(piece, time),
    }
}

fn melody_at(piece: &BenchPiece, time: f64) -> Option<(f64, f64, f64)> {
    let melody = &piece.melody;
    let index = melody.partition_point(|n| n.onset <= time + 0.25).checked_sub(1)?;
    let note = melody[index];
    let next = melody.get(index + 1).map_or(note.onset + note.duration, |n| n.onset);
    let mean = if index == 0 { 1.0 } else { (note.onset - melody[0].onset) / index as f64 };
    Some((next - note.onset, note.duration, mean))
}

fn read_chords(judgment: &Judgment) -> Vec<String> {
    judgment.chords.iter().map(|c| format!("{:?}: {}", c.role, describe(&c.segment))).collect()
}

/// The analyst's label at `time` and the two distinct labels before it, earliest first.
fn expert_labels(piece: &BenchPiece, time: f64) -> Vec<String> {
    let frames = &piece.analyses[0].1;
    let at = ((time / FRAME).round() as usize).min(frames.len().saturating_sub(1));
    let mut found: Vec<String> = Vec::new();
    for frame in (0..=at).rev() {
        let Some(label) = frames[frame] else { continue };
        let text = format!("{} {}", label.key.name(), label.figure());
        if found.last() != Some(&text) {
            found.push(text);
        }
        if found.len() == 3 {
            break;
        }
    }
    found.reverse();
    found
}
