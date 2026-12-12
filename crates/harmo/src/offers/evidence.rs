//! Chooses the readings offered for a moment by each reading's own evidence in the music heard by the report
//! point, judging its chord and its key apart, rather than by how far its hypothesis's score falls below the best.
//!
//! A chord has evidence where its root, third and any seventh sound, its bass sounds lowest, and it fits the notes
//! nearly as well as any chord on a note sounding there (`notes`): a chord is identified by the notes that
//! sound, and without its root a chord "might be heard" as another (Kostka, Payne and Almén 2023, p. 121); its
//! inversion is "determined only by what member of the chord is in the bass" (p. 43); and a note outside the chord
//! at the moment, such as a suspension or appoggiatura, is heard as decoration once it resolves (pp. 185–216). A key has evidence where the
//! notes heard recently lie in its scale as much as in any key's: the notes of a passage favour the keys whose
//! scales hold them (Temperley 2001, p. 188).

pub mod notes;

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::offer::pool::OfferPool;
use crate::pitch::Tpc;
use crate::rules::function::vocabulary::interpret;
use crate::theory::chord::Chord;
use crate::theory::label::Label;
use notes::{KeyEvidence, MomentNotes};

/// The readings chosen by their evidence, each with the hypothesis that holds it.
pub struct EvidenceReadings {
    /// The reading ranked first and those of the other hypotheses within the offer margin whose chord has evidence,
    /// in order of score, then each other key they hear, named with the chord of the first.
    pub near: Vec<(KeyHypothesisId, Label)>,
    /// The chords held further from the best score that the moment's slice states, each once, in order of score,
    /// then those that the slice states and no hypothesis hears.
    pub further: Vec<(KeyHypothesisId, Label)>,
    /// Which step chose each reading of `near` then `further`, for tracing where offers come from.
    pub sources: Vec<&'static str>,
}

/// Returns the readings of the moment that the music heard supports.
///
/// The reading ranked first is always chosen. Another hypothesis within `margin` of the best may take the evidence
/// for its chord from all it has heard of that chord since its segment began, as a seventh sounded earlier, a bass
/// struck at its start, or a suspension resolved just after the moment (`support_so_far`). One further from the best
/// needs the moment's slice to state its chord as clearly as any (`states`), since the notes of a beat or a segment,
/// with their passing notes and suspensions, support too many chords. Where a reading within the margin has no
/// evidence for its chord, its key is still offered, with the chord of the first reading chosen. A chord held
/// further from the best is named in the first key chosen that reads it, or failing that in its own key where the
/// notes heard recently support that key.
pub fn readings_by_evidence(heard: &Heard, pool: &OfferPool, margin: f32) -> EvidenceReadings {
    let notes = MomentNotes::of(heard);
    let is_near = |h: KeyHypothesisId| pool.best - pool.score(heard, h) <= margin;
    let held = pool.hypotheses.iter().filter(|&&h| !pool.is_merged(h));
    let (near, further): (Vec<_>, Vec<_>) =
        held.filter_map(|&h| Some((h, heard.reading_at(h, heard.now())?))).partition(|&(h, _)| is_near(h));
    let mut chosen: Vec<(KeyHypothesisId, Label)> = Vec::new();
    let mut sources: Vec<&'static str> = Vec::new();
    for (index, &(hypothesis, label)) in near.iter().enumerate() {
        if !is_chosen(&chosen, &label) && (index == 0 || notes.support_so_far(heard, hypothesis, &label)) {
            chosen.push((hypothesis, label));
            sources.push(if index == 0 { "first" } else { "near.evidence" });
        }
    }
    add_keys_without_chords(&mut chosen, &near);
    sources.resize(chosen.len(), "near.key");
    let near_count = chosen.len();
    let keys: Vec<Label> = chosen.iter().map(|(_, label)| *label).collect();
    let key_evidence = KeyEvidence::of(heard);
    for &(hypothesis, label) in &further {
        if has_chord_and_bass(&chosen, &label) || !notes.states(label.chord(), label.bass()) {
            continue;
        }
        let in_chosen_key = keys.iter().find_map(|key| named_in(*key, label.chord(), label.bass()));
        let named = in_chosen_key.or_else(|| key_evidence.supports(label.key).then_some(label));
        if let Some(named) = named.filter(|named| !is_chosen(&chosen, named)) {
            chosen.push((hypothesis, named));
            sources.push(if in_chosen_key.is_some() { "further.in_chosen_key" } else { "further.own_key" });
        }
    }
    if let Some(&(first_holder, _)) = chosen.first() {
        for (chord, bass) in notes.spelled_chords(heard) {
            let is_heard = chosen.iter().any(|(_, l)| l.chord() == chord && l.bass() == bass);
            if let (false, Some(label)) = (is_heard, keys.iter().find_map(|key| named_in(*key, chord, bass)))
            {
                chosen.push((first_holder, label));
                sources.push("further.unheld");
            }
        }
    }
    let further = chosen.split_off(near_count);
    EvidenceReadings { near: chosen, further, sources }
}

/// Adds, for each key of the readings within the margin that no reading chosen is heard in, the chord of the first
/// reading chosen named in that key: the key keeps its own evidence where the chord its hypothesis hears has none.
fn add_keys_without_chords(chosen: &mut Vec<(KeyHypothesisId, Label)>, near: &[(KeyHypothesisId, Label)]) {
    let Some(&(_, first)) = chosen.first() else { return };
    for &(hypothesis, label) in near {
        let is_key_new =
            !chosen.iter().any(|(_, seen)| seen.key == label.key && seen.tonicized == label.tonicized);
        let named = named_in(label, first.chord(), first.bass()).filter(|named| !is_chosen(chosen, named));
        if let (true, Some(named)) = (is_key_new, named) {
            chosen.push((hypothesis, named));
        }
    }
}

fn is_chosen(chosen: &[(KeyHypothesisId, Label)], label: &Label) -> bool {
    chosen.iter().any(|(_, seen)| seen == label)
}

fn has_chord_and_bass(chosen: &[(KeyHypothesisId, Label)], label: &Label) -> bool {
    chosen.iter().any(|(_, seen)| seen.chord() == label.chord() && seen.inversion == label.inversion)
}

/// Names the chord in the key of a reading, as the vocabulary reads it there, diatonic before applied.
fn named_in(reading: Label, chord: Chord, bass: Tpc) -> Option<Label> {
    let function = interpret(reading.key, chord).into_iter().next()?;
    Some(Label::new(function.key, function.tonicized, chord, bass))
}
