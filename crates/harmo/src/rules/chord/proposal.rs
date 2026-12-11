//! Proposes candidate chords from the notes of the slice where a segment would open,
//! and from the notes its dissonances resolve to.

use crate::engine::chord::hooks::ChordHook;
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::chord::ornament_figure::resolution;
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, QUALITIES};

pub const RULES: &[Rule] = &[
    Rule {
        id: "chord.propose_templates",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "Propose every triad and seventh-chord type that contains at least two of the slice's \
              pitches as spelled (or its only pitch, when there is just one).",
        citations: &[Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "ch. 3, pp. 38–44 (triad and seventh chord types); ch. 22, pp. 382–389 (augmented sixths)",
        }],
        principles: &[],
        explainers: &[],
        default_weight: 1.0,
        params: &[],
        hooks: &[Hook::Chord(ChordHook::Propose(propose_templates))],
    },
    Rule {
        id: "chord.propose_resolution",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "On a beat, also propose the chords that the bass makes with the notes above it once each \
                  note that moves by step within two quarter notes has moved: the chord that a suspension or \
                  appoggiatura on the beat resolves into, which the notes on the beat may not yet spell.",
        citations: &[Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 195 (suspensions almost always fall on accented beats, and their resolutions are \
                          almost always chord tones); p. 205 (appoggiaturas are as a rule accented and left by \
                          step); p. 211 (over a bass that arrives with the next chord, the upper notes of the \
                          chord before are suspensions)",
        }],
        principles: &[],
        explainers: &[],
        default_weight: 1.0,
        params: &[],
        hooks: &[Hook::Chord(ChordHook::Propose(propose_resolutions))],
    },
    Rule {
        id: "chord.keep_resolution",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "On a beat whose suspensions or appoggiaturas resolve by step within two quarter notes, keep \
                  the best readings of the chord they resolve into as candidates however poorly the notes \
                  on the beat fit it: the chord a dissonance resolves into is the harmony of the beat, \
                  though the notes struck on the beat do not yet spell it.",
        citations: &[Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 195 (suspensions almost always fall on accented beats, and their resolutions are \
                          almost always chord tones); p. 205 (appoggiaturas are as a rule accented and left by \
                          step)",
        }],
        principles: &[],
        explainers: &[],
        default_weight: 1.0,
        params: &[KEPT_READINGS],
        hooks: &[Hook::Chord(ChordHook::Keep(keep_resolutions))],
    },
];

/// How many of the best-fitting readings of each chord a beat resolves into stay candidates.
const KEPT_READINGS: Param = Param {
    index: 0,
    name: "readings",
    default: 1.0,
    unit: "readings",
    provenance: "measured: r52, round 52 (against none, on tune: 1 kept, the experts' shared reading +0.42 \
                 [+0.24, +0.60]; 2 gained +0.52 but added unexplained chords in Early choral beyond the \
                 tolerance; 4 kept as many on TAVERN and the Mozart sonatas as 2)",
};

/// Names, on a beat, the chords that hold the bass and every pitch the upper notes resolve into,
/// each with `KEPT_READINGS` readings to keep.
fn keep_resolutions(slices: &[Slice], index: usize, params: &[f64]) -> Vec<(Chord, usize)> {
    let slice = &slices[index];
    let is_beat = slice.metric_level >= RESOLUTION_LEVEL && !slice.is_single_line();
    let Some(bass) = slice.bass().filter(|_| is_beat) else { return vec![] };
    let upper = slice.notes.iter().filter(|n| n.midi != bass.midi);
    let moved = |note| resolution(slices, index, note).map(|(_, to)| to.tpc);
    let resolved: Vec<(Tpc, Option<Tpc>)> = upper.map(|n| (n.tpc, moved(n))).collect();
    if resolved.iter().all(|(_, to)| to.is_none()) {
        return vec![];
    }
    let pitches: Vec<Tpc> = resolved.iter().map(|&(tpc, to)| to.unwrap_or(tpc)).chain([bass.tpc]).collect();
    let count = KEPT_READINGS.read(params) as usize;
    let holds_all = |chord: &Chord| pitches.iter().all(|&p| chord.member_index(p).is_some());
    templates_of(pitches.clone()).into_iter().filter(holds_all).map(|chord| (chord, count)).collect()
}

fn propose_templates(slices: &[Slice], index: usize) -> Vec<Chord> {
    templates_of(slices[index].notes.iter().map(|n| n.tpc).collect())
}

/// The weakest metric level at which a slice's resolutions are proposed: the beat.
const RESOLUTION_LEVEL: u8 = 2;

/// Proposes, on a beat, the chords that contain the bass and at least two of the pitches sounding once
/// each upper note that moves by step within the look-ahead is replaced by the note it moves to.
fn propose_resolutions(slices: &[Slice], index: usize) -> Vec<Chord> {
    let slice = &slices[index];
    let is_beat = slice.metric_level >= RESOLUTION_LEVEL && !slice.is_single_line();
    let Some(bass) = slice.bass().filter(|_| is_beat) else { return vec![] };
    let upper = slice.notes.iter().filter(|n| n.midi != bass.midi);
    let moved = |note| resolution(slices, index, note).map(|(_, to)| to.tpc);
    let resolved: Vec<(Tpc, Option<Tpc>)> = upper.map(|n| (n.tpc, moved(n))).collect();
    if resolved.iter().all(|(_, to)| to.is_none()) {
        return vec![];
    }
    let pitches = resolved.iter().map(|&(tpc, to)| to.unwrap_or(tpc)).chain([bass.tpc]).collect();
    templates_of(pitches).into_iter().filter(|chord| chord.member_index(bass.tpc).is_some()).collect()
}

/// Returns every chord template that contains at least two of the pitches, or the only pitch when there is one.
fn templates_of(mut pitches: Vec<Tpc>) -> Vec<Chord> {
    pitches.sort();
    pitches.dedup();
    let required = pitches.len().min(2);
    let mut chords: Vec<Chord> = Vec::new();
    for &pitch in &pitches {
        for &quality in &QUALITIES {
            for interval in quality.template() {
                let chord = Chord::new(pitch - interval, quality);
                let matched = pitches.iter().filter(|&&p| chord.member_index(p).is_some()).count();
                if matched >= required && !chords.contains(&chord) {
                    chords.push(chord);
                }
            }
        }
    }
    chords
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;
    use crate::theory::chord::Quality;

    fn note(name: &str, midi: i32, attacked: bool) -> SliceNote {
        SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi,
            attacked,
            part: 0,
            voice: 1,
            melody: false,
            onset_level: 0,
        }
    }

    fn slice(start: f64, notes: Vec<SliceNote>, metric_level: u8) -> Slice {
        Slice {
            start,
            duration: 0.5,
            notes,
            measure: 0,
            metric_level,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Eb under Ab, D and F on a downbeat, which move to G, Eb and G a beat later, as in Mozart's K. 333/ii, m. 75.
    #[test]
    fn a_beat_proposes_the_chord_its_dissonances_resolve_into() {
        let slices = vec![
            slice(
                0.0,
                vec![note("Eb", 51, true), note("Ab", 68, true), note("D", 74, true), note("F", 77, true)],
                4,
            ),
            slice(
                1.0,
                vec![note("Eb", 51, false), note("G", 67, true), note("Eb", 75, true), note("G", 79, true)],
                2,
            ),
        ];
        let tonic = Chord::new(tpc_from_name("Eb").unwrap(), Quality::Major);
        assert!(propose_resolutions(&slices, 0).contains(&tonic));
    }

    /// The same beat keeps the chord its dissonances resolve into, and no chord that lacks one of those pitches.
    #[test]
    fn a_beat_keeps_only_the_chords_that_hold_its_resolution() {
        let slices = vec![
            slice(
                0.0,
                vec![note("Eb", 51, true), note("Ab", 68, true), note("D", 74, true), note("F", 77, true)],
                4,
            ),
            slice(
                1.0,
                vec![note("Eb", 51, false), note("G", 67, true), note("Eb", 75, true), note("G", 79, true)],
                2,
            ),
        ];
        let tonic = Chord::new(tpc_from_name("Eb").unwrap(), Quality::Major);
        let kept: Vec<Chord> = keep_resolutions(&slices, 0, &[1.0]).into_iter().map(|(c, _)| c).collect();
        assert!(
            kept.contains(&tonic)
                && kept.iter().all(|c| c.member_index(tpc_from_name("G").unwrap()).is_some())
        );
    }
}
