//! Trial: decides which readings to offer for a moment from each reading's own evidence in the notes, in place of
//! its score's distance from the best score.
//!
//! Every reading that a hypothesis holds for the moment, at any distance from the best, is a candidate. Its chord has
//! evidence where its root and third sound (and its seventh, if it names one), its bass sounds lowest, and it fits
//! the notes nearly as well as any chord on a note sounding there (`HARMO_EVIDENCE_TOL`, per unit of sounding
//! duration), by the template fit of the surface split (Pardo and Birmingham 2002). A chord is identified by the
//! notes that sound, and without its root a chord "might be heard" as another (Kostka, Payne and Almén 2023,
//! p. 121); its inversion is "determined only by what member of the chord is in the bass" (p. 43).
//!
//! The notes are those of the moment's slice and of its beat. A reading within the offer margin may also take its
//! evidence from what has been heard of its chord so far, from the start of its segment, with the bass struck there
//! or remembered below the notes sounding; the others need evidence at the moment, and each chord among them is
//! offered once. The notes at a moment say little of the key beyond the chord, so the keys stay with the search: a
//! chord held only beyond the margin is named in the first key of the readings chosen within it that reads it, as
//! is a chord that the notes alone spell. Where the notes of the beat state no chord, they give no evidence, and the
//! offer margin decides as before.

use super::figure_offers::BEAT_LEVEL;
use super::offer_pool::OfferPool;
use super::offer_second_harmony::{QUALITIES, Window, set_of, window_notes};
use super::surface_fit::{PcWeights, fit};
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::function_vocabulary::interpret;
use crate::theory::chord::Chord;
use crate::theory::label::Label;
use std::sync::OnceLock;

/// The trial's settings, read once from the environment.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// Whether the trial is on (`HARMO_EVIDENCE`, unset or not "0").
    pub on: bool,
    /// How far below the best-fitting chord, in fit per unit of sounding duration, a chord may fit
    /// (`HARMO_EVIDENCE_TOL`, 0.25 by default).
    pub tolerance: f64,
    /// Whether the reading of the best-scoring hypothesis is offered whatever its evidence (`HARMO_EVIDENCE_KEEP`).
    pub keep_best: bool,
    /// Whether the readings within the offer margin are offered whatever their evidence (`HARMO_EVIDENCE_CLOSE`).
    pub keep_close: bool,
    /// Whether a chord held beyond the margin is offered in its holder's key (`HARMO_EVIDENCE_HELDKEY`), rather
    /// than in the first key offered that reads it.
    pub held_key: bool,
    /// Whether the notes of a held reading's segment so far count as evidence (`HARMO_EVIDENCE_SEGMENT` not "0").
    pub segment: bool,
    /// Whether the bass must sound lowest (`HARMO_EVIDENCE_NOBASS` unset).
    pub bass: bool,
    /// Whether chords that the notes spell and no hypothesis hears are offered (`HARMO_EVIDENCE_SPELLED`).
    pub spelled: bool,
}

pub fn settings() -> Settings {
    static SETTINGS: OnceLock<Settings> = OnceLock::new();
    *SETTINGS.get_or_init(|| {
        let var = |name: &str| std::env::var(name).ok();
        Settings {
            on: var("HARMO_EVIDENCE").as_deref() != Some("0"),
            tolerance: var("HARMO_EVIDENCE_TOL").and_then(|v| v.parse().ok()).unwrap_or(0.25),
            keep_best: var("HARMO_EVIDENCE_KEEP").as_deref() == Some("1"),
            spelled: var("HARMO_EVIDENCE_SPELLED").as_deref() != Some("0"),
            keep_close: var("HARMO_EVIDENCE_CLOSE").as_deref() == Some("1"),
            held_key: var("HARMO_EVIDENCE_HELDKEY").as_deref() == Some("1"),
            bass: var("HARMO_EVIDENCE_NOBASS").is_none(),
            segment: var("HARMO_EVIDENCE_SEGMENT").as_deref() != Some("0"),
        }
    })
}

/// Returns the readings of the moment to offer, in the order of their holders' scores, those that the notes spell
/// and no hypothesis hears last: every reading held whose chord has evidence, the first holder of each chord at any
/// distance from the best and the others within `margin`.
pub fn readings_by_evidence(heard: &Heard, pool: &OfferPool, margin: f32) -> Vec<(KeyHypothesisId, Label)> {
    let notes = MomentNotes::of(heard);
    let settings = settings();
    if !notes.states_a_chord() {
        return vec![];
    }
    let held: Vec<(KeyHypothesisId, Label, bool)> = pool
        .hypotheses
        .iter()
        .filter(|&&h| !pool.is_merged(h))
        .filter_map(|&h| {
            Some((h, heard.reading_at(h, heard.now())?, pool.best - pool.score(heard, h) <= margin))
        })
        .collect();
    let mut chosen: Vec<(KeyHypothesisId, Label)> = Vec::new();
    for (index, &(hypothesis, label, _)) in held.iter().enumerate().filter(|(_, (_, _, close))| *close) {
        let is_exempt = settings.keep_close || (index == 0 && settings.keep_best);
        let is_new = !chosen.iter().any(|(_, seen)| *seen == label);
        if is_new && (is_exempt || notes.supports_held(heard, hypothesis, &label, settings.tolerance)) {
            chosen.push((hypothesis, label));
        }
    }
    let keys: Vec<Label> = chosen.iter().map(|(_, l)| *l).collect();
    for &(hypothesis, label, _) in held.iter().filter(|(_, _, close)| !*close) {
        if same_bass(&chosen, &label) || !notes.supports(&label, settings.tolerance) {
            continue;
        }
        let named = if settings.held_key {
            Some(label)
        } else {
            keys.iter().find_map(|key| named_in(*key, label.chord(), label.bass()))
        };
        if let Some(named) = named.filter(|n| !chosen.iter().any(|(_, seen)| seen == n)) {
            chosen.push((hypothesis, named));
        }
    }
    if settings.spelled {
        for (chord, bass) in notes.spelled_chords(settings.tolerance) {
            let is_heard = chosen.iter().any(|(_, l)| l.chord() == chord && l.bass() == bass);
            let named = keys.iter().find_map(|key| named_in(*key, chord, bass));
            if let (false, Some(label), Some(&(holder, _))) = (is_heard, named, chosen.first()) {
                chosen.push((holder, label));
            }
        }
    }
    chosen
}

fn same_bass(chosen: &[(KeyHypothesisId, Label)], label: &Label) -> bool {
    chosen.iter().any(|(_, seen)| seen.chord() == label.chord() && seen.inversion == label.inversion)
}

/// Names the chord in the key of a reading, as the vocabulary reads it there, diatonic before applied.
fn named_in(reading: Label, chord: Chord, bass: Tpc) -> Option<Label> {
    let function = interpret(reading.key, chord).into_iter().next()?;
    Some(Label::new(function.key, function.tonicized, chord, bass))
}

/// The notes of a moment: those of its slice and of its beat, with the lowest notes since the beat began.
struct MomentNotes {
    windows: [(PcWeights, Vec<Tpc>); 2],
    lowest: Vec<u8>,
    slice_classes: u16,
}

impl MomentNotes {
    fn of(heard: &Heard) -> MomentNotes {
        let (slices, now) = (heard.slices(), heard.now());
        let onset = (0..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(now);
        let lowest = (onset..=now).filter_map(|i| slices[i].bass()).map(|n| pitch_class(n.tpc)).collect();
        let slice_classes = slices[now].notes.iter().fold(0u16, |set, n| set | 1 << pitch_class(n.tpc));
        MomentNotes {
            windows: [window_notes(heard, Window::Moment), window_notes(heard, Window::Beat)],
            lowest,
            slice_classes,
        }
    }

    /// Reports whether the notes support the reading's chord, bass and seventh.
    fn supports(&self, label: &Label, tolerance: f64) -> bool {
        let chord = label.chord();
        (!settings().bass || self.lowest.contains(&pitch_class(label.bass())))
            && self.windows.iter().any(|window| fits_nearly_best(chord, window, tolerance))
    }

    /// Reports whether the notes support a held reading: as `supports`, where the notes heard of its chord so far,
    /// from the start of its segment to the moment, count as a third window, and the bass struck at the segment's
    /// start or remembered below the notes sounding counts as heard.
    fn supports_held(
        &self,
        heard: &Heard,
        hypothesis: KeyHypothesisId,
        label: &Label,
        tolerance: f64,
    ) -> bool {
        if !settings().segment {
            return self.supports(label, tolerance);
        }
        let Some(segment) = heard.segment_at(hypothesis, heard.now()) else { return false };
        let (slices, now) = (heard.slices(), heard.now());
        let start = (segment.heard.start as usize).min(now);
        let class = pitch_class(label.bass());
        let remembered = heard.bass_memory(now).and_then(|m| m.held).map(|b| pitch_class(b.tpc));
        let is_bass_heard = !settings().bass
            || self.lowest.contains(&class)
            || slices[start].bass().is_some_and(|b| pitch_class(b.tpc) == class)
            || remembered == Some(class);
        let so_far = span_notes(slices, start, now);
        let chord = label.chord();
        is_bass_heard
            && (self.windows.iter().any(|window| fits_nearly_best(chord, window, tolerance))
                || fits_nearly_best(chord, &so_far, tolerance))
    }

    /// Reports whether the notes of the moment's beat state a chord: the root, third and fifth of a triad, or the
    /// root, third and seventh of a seventh chord, on a note sounding there. Where they state none, as in a single
    /// line or two voices, the notes leave the harmony open and give no evidence for one reading over another.
    fn states_a_chord(&self) -> bool {
        let (weights, spelled) = &self.windows[1];
        let sounds = |tpc: Tpc| weights[pitch_class(tpc) as usize] > 0.0;
        let stated = |chord: Chord| {
            let members: Vec<Tpc> = chord.members().collect();
            sounds(members[0]) && sounds(members[1]) && members[2..].iter().any(|&m| sounds(m))
        };
        spelled.iter().flat_map(|&root| QUALITIES.iter().map(move |&q| Chord::new(root, q))).any(stated)
    }

    /// Returns the chords on the notes sounding in the slice, each over the lowest of its members there, that
    /// sound at least three members in the slice and fit nearly as well as the best chord in both windows.
    fn spelled_chords(&self, tolerance: f64) -> Vec<(Chord, Tpc)> {
        let roots = &self.windows[0].1;
        let candidates = roots.iter().flat_map(|&root| QUALITIES.iter().map(move |&q| Chord::new(root, q)));
        let members_sounding = |chord: Chord| {
            chord.members().filter(|&m| self.slice_classes & (1 << pitch_class(m)) != 0).count()
        };
        let bass_of = |chord: Chord| {
            let lowest = *self.lowest.last()?;
            chord.members().find(|&m| pitch_class(m) == lowest)
        };
        candidates
            .filter(|&chord| members_sounding(chord) >= 3)
            .filter(|&chord| self.windows.iter().all(|window| fits_nearly_best(chord, window, tolerance)))
            .filter_map(|chord| Some((chord, bass_of(chord)?)))
            .collect()
    }
}

/// Returns how long each pitch class sounds from slice `start` to slice `end`, and the spellings sounding there.
fn span_notes(slices: &[crate::score::slicing::Slice], start: usize, end: usize) -> (PcWeights, Vec<Tpc>) {
    let mut weights = [0.0; 12];
    let mut spelled = Vec::new();
    for slice in &slices[start..=end] {
        let mut seen = 0u16;
        for note in &slice.notes {
            let class = pitch_class(note.tpc);
            if seen & (1 << class) == 0 {
                weights[class as usize] += slice.duration;
                seen |= 1 << class;
            }
            if !spelled.contains(&note.tpc) {
                spelled.push(note.tpc);
            }
        }
    }
    (weights, spelled)
}

/// Reports whether the chord's root, third and any seventh sound in the window, and it fits the window's notes
/// within `tolerance` of the best chord on a note sounding there, per unit of sounding duration.
fn fits_nearly_best(chord: Chord, (weights, spelled): &(PcWeights, Vec<Tpc>), tolerance: f64) -> bool {
    let total: f64 = weights.iter().sum();
    let sounds = |tpc: Tpc| weights[pitch_class(tpc) as usize] > 0.0;
    let defining = chord.members().enumerate().filter(|&(i, _)| i != 2).map(|(_, m)| m);
    if total <= 0.0 || !defining.into_iter().all(sounds) {
        return false;
    }
    let best = spelled
        .iter()
        .flat_map(|&root| QUALITIES.iter().map(move |&q| Chord::new(root, q)))
        .map(|c| fit(set_of(c), weights))
        .fold(f64::NEG_INFINITY, f64::max);
    fit(set_of(chord), weights) / total >= best / total - tolerance
}
