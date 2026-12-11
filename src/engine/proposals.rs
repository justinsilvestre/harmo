//! The new readings that the search proposes for a segment opening on a slice.

use super::candidate_cut::CandidateCut;
use super::chord_hooks::ChordSliceContext;
use super::fit::{KeyFits, chord_fits};
use super::hypothesis::Admission;
use super::key_contexts::KeySliceContext;
use super::model::{ChordSegment, Reading};
use super::moment::Moment;
use super::ruleset::RuleSet;
use super::search::Config;
use super::segment_extension::open_segment;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use std::collections::HashMap;

/// A score made of a part from each layer's rules.
#[derive(Clone, Copy, Default)]
pub struct LayerScores {
    pub chord: f32,
    pub key: f32,
}

impl LayerScores {
    pub fn total(self) -> f32 {
        self.chord + self.key
    }
}

/// A chord proposed for a segment opening on a slice.
pub struct ProposedChord {
    pub chord: Chord,
    /// The chord slice rules' score of the chord on the opening slice.
    pub fit: f32,
    /// The chord segment that the chord opens on the slice.
    pub segment: ChordSegment,
}

/// A new reading for a segment opening on a slice, with its fit to that slice.
pub struct Opening {
    pub reading: Reading,
    /// The slice rules' scores of the reading on the opening slice.
    pub fit: LayerScores,
    /// The index of the reading's chord in `Proposals::chords`.
    pub chord_index: usize,
    /// The rule that kept the reading past the limit on candidates, with its cost,
    /// which `fit.key` includes. `None` for a reading that the limit kept.
    pub admitted: Option<Admission>,
}

pub struct Proposals {
    /// The chords proposed, in order and without repeats.
    pub chords: Vec<ProposedChord>,
    /// The new readings considered, best-fitting first, followed by the rival candidates of those.
    pub openings: Vec<Opening>,
    /// The readings that the limit on candidates dropped. `None` unless `Config::record_pruning` is set.
    pub cut: Option<CandidateCut>,
}

/// Proposes chords for a segment opening on the moment's slice, in order and without repeats.
pub fn propose_chords(moment: &Moment, rules: &RuleSet) -> Vec<ProposedChord> {
    let propose = |chord| propose_chord(chord, moment, rules);
    rules.chord.propose(moment.slices, moment.index).into_iter().map(propose).collect()
}

/// Proposes new readings of the proposed chords for a segment opening on the moment's slice,
/// and keeps the `Config::candidate_limit` that fit it best,
/// with the rival candidates that rules name for them.
pub fn propose(chords: Vec<ProposedChord>, moment: &Moment, rules: &RuleSet, config: &Config) -> Proposals {
    let fit = |reading: Reading| fit_opening(reading, &chords, moment, rules);
    let mut proposed = readings(&chords, moment.slice(), rules);
    let limit = match &config.fit {
        Some(basis) => {
            let key_fits = KeyFits::of(&moment.layers.pitch[moment.index]);
            let mut chord_fit: HashMap<Chord, bool> = HashMap::new();
            proposed.retain(|reading| {
                key_fits.shortfall(reading.function.key) <= basis.key_margin
                    && (basis.chord_test == 0
                        || *chord_fit.entry(reading.chord).or_insert_with(|| {
                            chord_fits(moment.slices, moment.index, reading.chord, true, basis.chord_test)
                        }))
            });
            usize::MAX
        }
        None => config.candidate_limit,
    };
    let mut openings: Vec<Opening> = proposed.into_iter().map(fit).collect();
    openings.sort_by(|a, b| b.fit.total().total_cmp(&a.fit.total()));
    let rest = openings.split_off(limit.min(openings.len()));
    let rivals = rival_candidates(&openings, moment.slice(), rules);
    let (mut named, rest): (Vec<Opening>, Vec<Opening>) =
        rest.into_iter().partition(|opening| admission(&rivals, &opening.reading).is_some());
    for opening in &mut named {
        let (admitted, weight) = admission(&rivals, &opening.reading).expect("the reading was named");
        opening.fit.key += admitted.raw * weight;
        opening.admitted = Some(admitted).filter(|a| a.raw != 0.0);
    }
    openings.extend(named);
    let (kept, dropped) = kept_beyond_limit(rest, &chords, moment, rules);
    openings.extend(kept);
    let cut = config.record_pruning.then(|| CandidateCut::of(&openings, &dropped));
    Proposals { chords, openings, cut }
}

fn propose_chord(chord: Chord, moment: &Moment, rules: &RuleSet) -> ProposedChord {
    let fit = rules.chord.score_slice(&ChordSliceContext::at(moment.slices, moment.index, chord, true));
    ProposedChord { chord, fit, segment: open_segment(chord, moment, rules) }
}

/// Returns every reading of a proposed chord in a proposed key that the interpreters allow,
/// without repeats.
fn readings(chords: &[ProposedChord], slice: &Slice, rules: &RuleSet) -> Vec<Reading> {
    let keys = rules.key.propose(slice);
    let mut readings: Vec<Reading> = Vec::new();
    for &ProposedChord { chord, .. } in chords {
        for &key in &keys {
            for interpret in &rules.key.interpreters {
                readings
                    .extend(interpret(key, chord).into_iter().map(|function| Reading { chord, function }));
            }
        }
    }
    // Listing readings by key first decides the order of readings that fit the slice equally well.
    readings.sort_by_key(|r| (r.function.key, r.chord, r.function.tonicized, r.function.category));
    readings.dedup();
    readings
}

fn fit_opening(reading: Reading, chords: &[ProposedChord], moment: &Moment, rules: &RuleSet) -> Opening {
    let chord_index =
        chords.binary_search_by_key(&reading.chord, |c| c.chord).expect("a reading's chord was proposed");
    let context = KeySliceContext::at(moment.heard(), moment.index, &reading, true);
    let fit = LayerScores { chord: chords[chord_index].fit, key: rules.key.score_slice(&context) };
    Opening { reading, fit, chord_index, admitted: None }
}

/// A rival reading named by a rule, with the rule's admission of it and the rule's weight.
type Named = (Reading, Admission, f32);
/// Splits the readings beyond the limit into those that keep-rules name, the best-fitting readings
/// of each chord they name up to its count, and the rest, both best-fitting first.
fn kept_beyond_limit(
    rest: Vec<Opening>,
    chords: &[ProposedChord],
    moment: &Moment,
    rules: &RuleSet,
) -> (Vec<Opening>, Vec<Opening>) {
    let mut quotas = rules.chord.kept(moment.slices, moment.index);
    if quotas.is_empty() {
        return (Vec::new(), rest);
    }
    let mut kept = Vec::new();
    let mut dropped = Vec::new();
    for opening in rest {
        let chord = chords[opening.chord_index].chord;
        match quotas.iter_mut().find(|(c, n)| *c == chord && *n > 0) {
            Some(quota) => {
                quota.1 -= 1;
                kept.push(opening);
            }
            None => dropped.push(opening),
        }
    }
    (kept, dropped)
}

/// Returns the rival readings that the rival-candidate rules name for the openings.
fn rival_candidates(openings: &[Opening], slice: &Slice, rules: &RuleSet) -> Vec<Named> {
    let rivals_of = |opening: &Opening| {
        let rules = rules.key.rival_candidate.iter();
        let named = |scorer: &super::key_rules::RivalScorer| {
            let rival = (scorer.rival_of)(&opening.reading, slice, &scorer.params)?;
            Some((rival.reading, Admission { rule: scorer.rule, raw: -rival.cost }, scorer.weight))
        };
        rules.filter_map(named).collect::<Vec<_>>()
    };
    openings.iter().flat_map(rivals_of).collect()
}

/// Returns the cheapest admission by which a reading is named as a rival, whatever its category,
/// with the weight of the rule that names it, or `None` if it is not named.
fn admission(named: &[Named], reading: &Reading) -> Option<(Admission, f32)> {
    let is_it = |r: &Reading| {
        r.function.key == reading.function.key
            && r.chord == reading.chord
            && r.function.tonicized == reading.function.tonicized
    };
    let admissions = named.iter().filter(|(rival, ..)| is_it(rival)).map(|&(_, a, w)| (a, w));
    admissions.max_by(|a, b| (a.0.raw * a.1).total_cmp(&(b.0.raw * b.1)))
}
