//! A probe of cadences and phrase endings placed where the music states no harmony: for each cadence
//! detected and each phrase ending placed, in the reading ranked first at the end and the readings held at each moment, how
//! many members of its chords sound, whether it lies in a single line, and whether it matches a label.

use harmo::engine::model::KeySegment;
use harmo::engine::path::settled_segments;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::readers::cadence::judgment::{Judgment, Role};
use harmo::readers::cadence::reader::CadenceListener;
use harmo::readers::cadence::reader::judgments_top;
use harmo::readers::cadence::trace::describe;
use harmo::readers::cadence::{Cadence, CadenceKind};
use harmo::readers::phrase::conditions::{ending_slices_now, ending_slices_top};
use harmo::readers::phrase::melody::MelodyNote;
use harmo::score::slicing::Slice;
use harmo_bench::cadence::labels::CadenceLabel;
use harmo_bench::cadence::matching::match_pairs;
use harmo_bench::differences::line::texture::{LineTexture, find_line_stretches};
use harmo_bench::runner::{BenchPiece, EvalConfig};
use rayon::prelude::*;
use serde::Serialize;

/// How far past an onset the probe hears, in quarter notes.
const LOOK_AHEAD: f64 = 2.0;

/// One cadence detected or one phrase ending placed.
#[derive(Serialize)]
pub struct LoneSite {
    pub piece: String,
    pub corpus: String,
    /// `cadence` or `phrase`.
    pub what: &'static str,
    /// `top` or `now`.
    pub reading: &'static str,
    pub kind: Option<String>,
    pub measure: usize,
    pub time: f64,
    /// Whether a label matches it; `None` where the piece has no labels of its kind.
    pub matched: Option<bool>,
    /// How many members of the arrival's chord sound in its first two quarter notes (first-ranked reading only).
    pub arrival_members: Option<usize>,
    /// How many members of the dominant's chord sound in it (first-ranked reading only; for a half cadence, the arrival).
    pub dominant_members: Option<usize>,
    /// The texture of the stretch of one pitch class that contains the site, if one does.
    pub texture: Option<&'static str>,
    /// For a cadence of the reading ranked first at the end, whether at most one note sounds at a time in the arrival's first
    /// two quarter notes.
    pub single_voice: Option<bool>,
    /// For an authentic or deceptive cadence of the reading ranked first at the end, whether at most one note sounds at a time in
    /// its dominant's first two quarter notes.
    pub dominant_single_voice: Option<bool>,
    /// For a phrase ending in music of one pitch class, whether another part continues the line before the
    /// melody's next note, within two quarter notes.
    pub line_continues: Option<bool>,
    /// For a phrase ending, whether it is the melody's last note before a fermata ends. For a `fermata` site,
    /// always true; its `matched` says whether a phrase label lies at it.
    pub fermata: Option<bool>,
    /// For a `fermata` site, the first-ranked reading's chord under the fermata.
    pub chord: Option<String>,
}

/// Returns the sites of every piece.
pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<LoneSite> {
    pieces.par_iter().flat_map(|p| piece_sites(p, rules, config)).collect()
}

fn piece_sites(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<LoneSite> {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let slices = &piece.slices;
    let textures = textures(slices);
    let corpus = piece.sets.iter().find(|s| s.starts_with("tune-")).cloned().unwrap_or_default();
    let site = |what, reading, slice: usize, matched| LoneSite {
        piece: piece.id.clone(),
        corpus: corpus.clone(),
        what,
        reading,
        kind: None,
        measure: slices[slice].measure,
        time: slices[slice].start,
        matched,
        arrival_members: None,
        dominant_members: None,
        texture: textures[slice].map(LineTexture::name),
        line_continues: None,
        single_voice: None,
        fermata: None,
        chord: None,
        dominant_single_voice: None,
    };
    let labels = piece.cadence_labels.as_ref().map(|l| l.labels.as_slice());
    let top = judgments_top(&analysis, slices, config.offers.offer_lag);
    let lag = config.offers.offer_lag;
    let moments = Heard::moments(&analysis, slices, lag);
    let moments = moments.map(|heard| heard.with_score(&piece.melody, &piece.measures));
    let mut listener = CadenceListener::default();
    let now: Vec<Cadence> = moments.filter_map(|heard| listener.hear(&heard, lag)).collect();
    let settled = Heard::moments(&analysis, slices, config.offers.settled_lag);
    let now_endings = ending_slices_now(settled, lag);
    let mut sites = Vec::new();
    let top_matched =
        matches(labels, &top.iter().map(|j| slices[j.cadence().slice].start).collect::<Vec<_>>());
    for (judgment, matched) in top.iter().zip(top_matched) {
        let dominant = judgment.chord(Role::Dominant).unwrap_or(judgment.arrival());
        sites.push(LoneSite {
            kind: Some(judgment.kind.abbreviation().into()),
            arrival_members: Some(members_sounding(slices, judgment.arrival(), LOOK_AHEAD)),
            dominant_members: Some(members_sounding(slices, dominant, f64::INFINITY)),
            single_voice: Some(is_single_voice(slices, judgment.arrival())),
            dominant_single_voice: judgment.chord(Role::Dominant).map(|d| is_single_voice(slices, d)),
            ..site("cadence", "top", judgment.cadence().slice, matched)
        });
    }
    let now_matched = matches(labels, &now.iter().map(|c| slices[c.slice].start).collect::<Vec<_>>());
    for (cadence, matched) in now.iter().zip(now_matched) {
        sites.push(LoneSite {
            kind: Some(cadence.kind.abbreviation().into()),
            ..site("cadence", "now", cadence.slice, matched)
        });
    }
    let fermatas = fermata_slices(slices, &piece.melody);
    let top_segments: Vec<KeySegment> =
        settled_segments(&analysis, slices).iter().map(|s| analysis.layers.segment(s.hypothesis)).collect();
    let phrase_labels: Option<Vec<CadenceLabel>> = piece
        .phrase_ends
        .as_ref()
        .map(|ends| ends.iter().map(|&time| CadenceLabel { time, kind: None, key: None }).collect());
    let fermata_times: Vec<f64> = fermatas.iter().map(|&s| slices[s].start).collect();
    for (&slice, matched) in fermatas.iter().zip(matches(phrase_labels.as_deref(), &fermata_times)) {
        let chord = top_segments.iter().rev().find(|s| s.heard.start as usize <= slice).map(describe);
        sites.push(LoneSite { fermata: Some(true), chord, ..site("fermata", "score", slice, matched) });
    }
    let top_cadences: Vec<Cadence> = top.iter().map(Judgment::cadence).collect();
    for (reading, cadences, is_top) in [("top", &top_cadences, true), ("now", &now, false)] {
        let endings = if is_top { ending_slices_top(&analysis, slices, lag) } else { now_endings.clone() };
        let times: Vec<f64> = endings.iter().map(|&s| slices[s].start).collect();
        let matched = matches(phrase_labels.as_deref(), &times);
        for (&slice, matched) in endings.iter().zip(matched) {
            let kind = cadences.iter().find(|c| c.slice == slice).map(|c| c.kind);
            sites.push(LoneSite {
                kind: kind.map(|k: CadenceKind| k.abbreviation().into()),
                line_continues: Some(line_continues(slices, &piece.melody, slice)),
                fermata: Some(fermatas.contains(&slice)),
                ..site("phrase", reading, slice, matched)
            });
        }
    }
    sites
}

/// Returns the slices on which the melody's last note before each fermata ends begins, or the last attack of
/// the piece where no melody note begins after it. `Slice::phrase` counts the fermatas ended by each slice's start.
fn fermata_slices(slices: &[Slice], melody: &[MelodyNote]) -> Vec<usize> {
    let mut onsets: Vec<usize> =
        melody.iter().map(|note| slices.partition_point(|s| s.start < note.onset - 1e-6)).collect();
    onsets.extend(slices.iter().rposition(|slice| slice.notes.iter().any(|note| note.attacked)));
    onsets.retain(|&slice| slice < slices.len());
    onsets.sort_unstable();
    onsets.dedup();
    let mut found = Vec::new();
    for index in 1..slices.len() {
        if slices[index].phrase > slices[index - 1].phrase {
            let before = onsets.partition_point(|&slice| slice < index);
            found.extend(before.checked_sub(1).map(|last| onsets[last]));
        }
    }
    found.dedup();
    found
}

fn matches(labels: Option<&[CadenceLabel]>, times: &[f64]) -> Vec<Option<bool>> {
    let Some(labels) = labels else { return vec![None; times.len()] };
    let pairs = match_pairs(labels, times);
    (0..times.len()).map(|d| Some(pairs.iter().any(|&(_, found)| found == d))).collect()
}

/// Returns the texture of the stretch of one pitch class that contains each slice, if any.
fn textures(slices: &[Slice]) -> Vec<Option<LineTexture>> {
    let mut found = vec![None; slices.len()];
    for stretch in find_line_stretches(slices) {
        for index in stretch.slices.clone() {
            found[index] = Some(stretch.texture);
        }
    }
    found
}

/// Returns how many members of the segment's chord sound within it, no further than `within` quarter notes
/// past its onset.
fn members_sounding(slices: &[Slice], segment: &KeySegment, within: f64) -> usize {
    let first = segment.heard.start as usize;
    let end = slices[first].start + segment.heard.duration.min(within);
    let chord = segment.heard.chord;
    let mut heard = [false; 4];
    for slice in slices[first..].iter().take_while(|s| s.start < end - 1e-6) {
        for note in &slice.notes {
            if let Some(index) = chord.member_index(note.tpc) {
                heard[index] = true;
            }
        }
    }
    heard.iter().filter(|&&h| h).count()
}

/// Returns whether, after the melody note at `at`, a note of another part begins before the melody's next
/// note and within two quarter notes, with nothing but one pitch class at a time sounding until it.
fn line_continues(slices: &[Slice], melody: &[MelodyNote], at: usize) -> bool {
    let start = slices[at].start;
    let next_melody = melody.iter().map(|n| n.onset).find(|&t| t > start + 1e-6).unwrap_or(f64::INFINITY);
    let end = next_melody.min(start + LOOK_AHEAD);
    for slice in &slices[at..] {
        if slice.start >= end - 1e-6 {
            return false;
        }
        let is_line = slice.notes.iter().all(|n| n.tpc == slice.notes.first().map_or(n.tpc, |f| f.tpc));
        if !is_line {
            return false;
        }
        if slice.start > start + 1e-6 && slice.notes.iter().any(|n| n.attacked) {
            return true;
        }
    }
    false
}

fn is_single_voice(slices: &[Slice], segment: &KeySegment) -> bool {
    let first = segment.heard.start as usize;
    let end = slices[first].start + segment.heard.duration.min(LOOK_AHEAD);
    slices[first..].iter().take_while(|s| s.start < end - 1e-6).all(|s| s.notes.len() <= 1)
}
