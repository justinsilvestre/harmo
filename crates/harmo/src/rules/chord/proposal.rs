//! Proposes candidate chords from the notes of the slice where a segment would open,
//! and from the notes its dissonances resolve to.

use crate::engine::chord::hooks::ChordHook;
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::fires;
use crate::pitch::Tpc;
use crate::rules::chord::condition::arrival;
use crate::rules::chord::ornament_figure::{is_approached_by_step, resolution};
use crate::rules::sources::{BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, QUALITIES, Quality};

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
        params: &[],
        hooks: &[Hook::Chord(ChordHook::Propose(propose_templates))],
    },
    Rule {
        id: "chord.propose_resolution",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "On a beat, also propose the chords that the bass makes with the notes above it once each \
                  note that moves by step within two quarter notes has moved: the chord that a suspension or \
                  appoggiatura on the beat resolves into, which the notes on the beat may not yet spell. With \
                  `listener_tonic_arrival`, also propose the tonic where the bass leaves a dominant's root for \
                  the note a fifth below, on a beat or not. With `listener_resolution_named` 1, only a note held or \
                  struck again from the slice before, or leapt to, resolves; at 3, none on a beat that states a \
                  whole triad over its root; at 2, both.",
        citations: &[
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 195 (suspensions almost always fall on accented beats, and their resolutions are \
                          almost always chord tones); p. 205 (appoggiaturas are as a rule accented and left by \
                          step); p. 198 (the I chord begins as soon as the tonic note is reached in the bass); \
                          p. 211 (over a bass that arrives with the next chord, the upper notes of the \
                          chord before are suspensions)",
            },
            Citation {
                source: BURSTEIN_STRAUS_2016,
                locator: "p. 290 (if the chords sound like they follow a normal progression, the Roman numeral \
                          analysis should reflect this)",
            },
        ],
        principles: &[],
        explainers: &[],
        params: &[HELD_RESOLUTIONS],
        hooks: &[Hook::Chord(ChordHook::Propose(propose_resolutions))],
    },
];

/// Which pitches a chord proposed from a beat's resolutions must hold beside the bass.
/// 0: any two of the pitches sounding once each note that moves has moved; 1: every pitch a note moves to;
/// 2: every pitch sounding once each note that moves has moved.
const HELD_RESOLUTIONS: Param = Param {
    index: 0,
    name: "holds",
    default: 0.0,
    unit: "test (0, 1 or 2)",
    provenance: "cited: KPA p. 195 (the resolution of a suspension is almost always a chord tone) for 1 and 2; \
                 whether the notes that do not move must be held too is open in the sources, so 1 and 2 are \
                 both measured; 0 is the test before either, kept as the default",
};

fn propose_templates(slices: &[Slice], index: usize, _: &[f64]) -> Vec<Chord> {
    templates_of(slices[index].notes.iter().map(|n| n.tpc).collect())
}

/// The weakest metric level at which a slice's resolutions are proposed: the beat.
const RESOLUTION_LEVEL: u8 = 2;

/// Proposes, on a beat, the chords that contain the bass and at least two of the pitches sounding once
/// each upper note that moves by step within the look-ahead is replaced by the note it moves to,
/// and that hold the pitches `HELD_RESOLUTIONS` asks for.
fn propose_resolutions(slices: &[Slice], index: usize, params: &[f64]) -> Vec<Chord> {
    let mut chords = resolutions(slices, index, params);
    if is_on(Alternative::TonicArrivalProposed)
        && let Some(tonic) = arrival::tonic_reached(slices, index)
    {
        let templates = propose_templates(slices, index, &[]);
        for quality in [Quality::Major, Quality::Minor] {
            let chord = Chord::new(tonic, quality);
            if fires::is_on() && !chords.contains(&chord) && !templates.contains(&chord) {
                fires::print_chord("tonic_arrival", slices[index].start, chord);
            }
            if !chords.contains(&chord) {
                chords.push(chord);
            }
        }
    }
    chords
}

/// Proposes, on a beat, the chords the beat's dissonances resolve into (`propose_resolutions`).
fn resolutions(slices: &[Slice], index: usize, params: &[f64]) -> Vec<Chord> {
    resolutions_named(slices, index, params, is_named())
}

/// Proposes, on a beat, the chords the beat's moving notes resolve into, counting with `named` only the notes the
/// sources name as resolving there (`resolves_as_named`).
fn resolutions_named(slices: &[Slice], index: usize, params: &[f64], named: bool) -> Vec<Chord> {
    let Some(bass) = beat_bass(&slices[index]) else { return vec![] };
    let resolved = upper_resolutions(slices, index, bass);
    let resolved = if named { named_resolutions(slices, index, bass, resolved) } else { resolved };
    if resolved.iter().all(|(_, to)| to.is_none()) {
        return vec![];
    }
    resolved_into(&resolved, bass.tpc, params)
}

/// The chords the resolution proposer proposes at a slice without `ResolutionApproached`'s test of which notes
/// resolve, for the places where that test fires (`fires`).
pub fn loose_resolutions(slices: &[Slice], index: usize, params: &[f64]) -> Vec<Chord> {
    resolutions_named(slices, index, params, false)
}

/// Returns whether either test of which notes resolve is on (`ResolutionApproached`, `ResolutionOverTriad`).
fn is_named() -> bool {
    is_on(Alternative::ResolutionApproached) || is_on(Alternative::ResolutionOverTriad)
}

/// Keeps no resolution where the notes on the beat already state a whole major or minor triad over its root
/// (`states_root_triad`), with `ResolutionOverTriad`, and otherwise, with `ResolutionApproached`, the resolution of
/// each upper note that the sources name as resolving on the beat (`resolves_as_named`).
fn named_resolutions(
    slices: &[Slice],
    index: usize,
    bass: &SliceNote,
    resolved: Vec<(Tpc, Option<Tpc>)>,
) -> Vec<(Tpc, Option<Tpc>)> {
    if is_on(Alternative::ResolutionOverTriad) && states_root_triad(&slices[index], bass) {
        return resolved.into_iter().map(|(tpc, _)| (tpc, None)).collect();
    }
    if !is_on(Alternative::ResolutionApproached) {
        return resolved;
    }
    let upper = slices[index].notes.iter().filter(|n| n.midi != bass.midi);
    upper
        .zip(resolved)
        .map(|(n, (tpc, to))| (tpc, to.filter(|_| resolves_as_named(slices, index, n))))
        .collect()
}

/// Returns whether an upper note on a beat is one the sources name as resolving into the next chord: a suspension,
/// held or struck again at its own pitch from the slice before (KPA pp. 195-196: "the preparation is the tone
/// preceding the suspension, and it is the same pitch as the suspension"), or an appoggiatura, struck after a leap
/// ("all appoggiaturas are approached by leap and left by step", KPA p. 205). A note reached by step is a passing or
/// neighbor note, accented or not, which goes on to the next chord's tone rather than bringing that chord in.
fn resolves_as_named(slices: &[Slice], index: usize, note: &SliceNote) -> bool {
    let Some(before) = index.checked_sub(1).map(|i| &slices[i]) else { return false };
    let prepared = before.notes.iter().any(|n| n.midi == note.midi);
    let leapt = note.attacked && !before.notes.is_empty() && !is_approached_by_step(slices, index, note);
    prepared || leapt
}

/// Returns whether the pitches sounding at a slice are a whole major or minor triad with its root in the bass, and
/// nothing else: such a beat states its chord, and its voices that move by step move on to the next chord as passing
/// or neighbor notes (B&S p. 290: "if the chords sound like they follow a normal progression, the Roman numeral
/// analysis should reflect this").
fn states_root_triad(slice: &Slice, bass: &SliceNote) -> bool {
    let mut pitches: Vec<Tpc> = slice.notes.iter().map(|n| n.tpc).collect();
    pitches.sort();
    pitches.dedup();
    [Quality::Major, Quality::Minor].into_iter().any(|quality| {
        let mut triad: Vec<Tpc> = quality.template().iter().map(|&i| bass.tpc + i).collect();
        triad.sort();
        triad == pitches
    })
}

/// Returns the bass of a slice on a beat where more than one line sounds.
fn beat_bass(slice: &Slice) -> Option<&SliceNote> {
    let is_beat = slice.metric_level >= RESOLUTION_LEVEL && !slice.is_single_line();
    slice.bass().filter(|_| is_beat)
}

/// Returns each upper note's pitch with the pitch it moves to by step within the look-ahead, if it does.
fn upper_resolutions(slices: &[Slice], index: usize, bass: &SliceNote) -> Vec<(Tpc, Option<Tpc>)> {
    let upper = slices[index].notes.iter().filter(|n| n.midi != bass.midi);
    upper.map(|n| (n.tpc, resolution(slices, index, n).map(|(_, to)| to.tpc))).collect()
}

/// Returns the chords that hold the bass, at least two of the pitches sounding once each note that moves has
/// moved, and the pitches `HELD_RESOLUTIONS` asks for.
fn resolved_into(resolved: &[(Tpc, Option<Tpc>)], bass: Tpc, params: &[f64]) -> Vec<Chord> {
    let held: Vec<Tpc> = match HELD_RESOLUTIONS.read(params) as u8 {
        0 => vec![bass],
        1 => resolved.iter().filter_map(|&(_, to)| to).chain([bass]).collect(),
        _ => once_resolved(resolved, bass),
    };
    let holds_all = |chord: &Chord| held.iter().all(|&p| chord.member_index(p).is_some());
    templates_of(once_resolved(resolved, bass)).into_iter().filter(holds_all).collect()
}

/// Returns the pitches sounding once each note that moves has moved, with the bass.
fn once_resolved(resolved: &[(Tpc, Option<Tpc>)], bass: Tpc) -> Vec<Tpc> {
    resolved.iter().map(|&(tpc, to)| to.unwrap_or(tpc)).chain([bass]).collect()
}

/// A test by which a proposer did not propose a chord at a slice, for the trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unproposed {
    /// `chord.propose_templates`: fewer of the slice's pitches belong to the chord than it needs (`needed`).
    TooFewPitches { matched: usize, needed: usize },
    /// `chord.propose_resolution`: the slice is weaker than a beat, at this metric level.
    NotOnBeat { level: u8 },
    /// `chord.propose_resolution`: the slice sounds one pitch alone.
    SingleLine,
    /// `chord.propose_resolution`: no upper note moves by step within the look-ahead. `at_edge` where one does at a
    /// slice that starts at the look-ahead's end as written but falls just past it as reckoned.
    NothingResolves { at_edge: bool },
    /// `chord.propose_resolution`: the notes once resolved, with the bass, do not make the chord.
    ResolvesElsewhere,
    /// `chord.propose_resolution`, with `ResolutionApproached`: every upper note that moves by step was reached by
    /// step, neither held over nor leapt to, so none is a suspension or appoggiatura.
    NoneNamedResolves,
    /// `chord.propose_resolution`, with `ResolutionOverTriad`: the notes on the beat state a whole major or minor
    /// triad over its root.
    StatesTriad,
}

/// Returns, for each proposer that does not propose `chord` at slice `index`, its rule's id and the tests it fails,
/// in the order it applies them; the resolution proposer's look-ahead is checked as well where the beat test fails.
/// `params` are the resolution proposer's.
pub fn unproposed(
    slices: &[Slice],
    index: usize,
    chord: Chord,
    params: &[f64],
) -> Vec<(&'static str, Vec<Unproposed>)> {
    let mut misses = Vec::new();
    if !propose_templates(slices, index, &[]).contains(&chord) {
        let mut pitches: Vec<Tpc> = slices[index].notes.iter().map(|n| n.tpc).collect();
        pitches.sort();
        pitches.dedup();
        let matched = pitches.iter().filter(|&&p| chord.member_index(p).is_some()).count();
        let needed = pitches.len().min(2);
        misses.push(("chord.propose_templates", vec![Unproposed::TooFewPitches { matched, needed }]));
    }
    if !propose_resolutions(slices, index, params).contains(&chord) {
        let slice = &slices[index];
        let mut tests = Vec::new();
        if slice.metric_level < RESOLUTION_LEVEL {
            tests.push(Unproposed::NotOnBeat { level: slice.metric_level });
        }
        if slice.is_single_line() {
            tests.push(Unproposed::SingleLine);
        }
        if let Some(bass) = slice.bass() {
            let resolved = upper_resolutions(slices, index, bass);
            let named = is_named();
            let kept = if named {
                named_resolutions(slices, index, bass, resolved.clone())
            } else {
                resolved.clone()
            };
            if resolved.iter().all(|(_, to)| to.is_none()) {
                let upper = slice.notes.iter().filter(|n| n.midi != bass.midi);
                let at_edge = upper.into_iter().any(|n| resolves_at_edge(slices, index, n));
                tests.push(Unproposed::NothingResolves { at_edge });
            } else if kept.iter().all(|(_, to)| to.is_none()) {
                let over_triad = is_on(Alternative::ResolutionOverTriad) && states_root_triad(slice, bass);
                tests.push(if over_triad { Unproposed::StatesTriad } else { Unproposed::NoneNamedResolves });
            } else if !resolved_into(&kept, bass.tpc, params).contains(&chord) {
                tests.push(Unproposed::ResolvesElsewhere);
            }
        }
        misses.push(("chord.propose_resolution", tests));
    }
    misses
}

/// Returns whether the note moves by step at a slice that starts at the end of the look-ahead as written, to the
/// nearest hundredth of a quarter note, but past it as reckoned.
fn resolves_at_edge(slices: &[Slice], index: usize, note: &SliceNote) -> bool {
    let limit = slices[index].start + crate::rules::chord::ornament_figure::LOOK_AHEAD;
    let holds = |s: &Slice| s.notes.iter().any(|n| n.midi == note.midi && !n.attacked);
    let mut after = slices[index + 1..].iter().skip_while(|s| s.start <= limit && holds(s));
    let Some(edge) = after.next().filter(|s| s.start > limit && s.start - limit < 0.01) else { return false };
    let released = !holds(edge);
    released && edge.notes.iter().any(|n| n.attacked && (1..=2).contains(&(n.midi - note.midi).abs()))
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
        assert!(propose_resolutions(&slices, 0, &[0.0]).contains(&tonic));
    }

    /// F, B♭, E and G on a weak slice, the B♭ and G moving by step to A and F at a slice that starts a hair past two
    /// quarter notes later: neither proposer gives F major, and the trace is told each test that failed.
    #[test]
    fn a_chord_not_proposed_is_told_by_the_tests_each_proposer_failed() {
        let mut slices = vec![
            slice(
                0.0,
                vec![note("F", 41, true), note("Bb", 58, true), note("E", 64, true), note("G", 67, true)],
                0,
            ),
            slice(2.0 + 1e-9, vec![note("F", 41, false), note("A", 57, true), note("F", 65, true)], 0),
        ];
        slices[0].duration = 2.0 + 1e-9;
        let f_major = Chord::new(tpc_from_name("F").unwrap(), Quality::Major);
        assert!(!propose_templates(&slices, 0, &[]).contains(&f_major));
        assert!(!propose_resolutions(&slices, 0, &[0.0]).contains(&f_major));
        let misses = unproposed(&slices, 0, f_major, &[0.0]);
        assert_eq!(
            misses,
            vec![
                ("chord.propose_templates", vec![Unproposed::TooFewPitches { matched: 1, needed: 2 }]),
                (
                    "chord.propose_resolution",
                    vec![Unproposed::NotOnBeat { level: 0 }, Unproposed::NothingResolves { at_edge: true }]
                ),
            ]
        );
    }

    /// B under B, D♯ and F♯ on a beat, the three upper notes moving by step to A, C♯ and E, as in Bach's chorale 343,
    /// m. 11: E minor holds the bass and two of those pitches, but not C♯ or A.
    fn moving_off_a_dominant() -> Vec<Slice> {
        vec![
            slice(
                0.0,
                vec![note("B", 47, true), note("B", 59, true), note("D#", 63, true), note("F#", 66, true)],
                2,
            ),
            slice(
                0.5,
                vec![note("B", 47, false), note("A", 57, true), note("C#", 61, true), note("E", 64, true)],
                1,
            ),
        ]
    }

    #[test]
    fn a_chord_that_lacks_a_note_the_voices_move_to_is_proposed_only_by_the_looser_test() {
        let e_minor = Chord::new(tpc_from_name("E").unwrap(), Quality::Minor);
        let slices = moving_off_a_dominant();
        let proposed = |holds: f64| propose_resolutions(&slices, 0, &[holds]).contains(&e_minor);
        assert_eq!([proposed(0.0), proposed(1.0), proposed(2.0)], [true, false, false]);
    }

    /// The same beat with only the D♯ moving, to C♯: C♯ half-diminished holds the bass and the C♯ but not the F♯
    /// held above them.
    #[test]
    fn a_note_that_does_not_move_must_be_held_only_by_the_strictest_test() {
        let mut slices = moving_off_a_dominant();
        slices[1].notes =
            vec![note("B", 47, false), note("B", 59, false), note("C#", 61, true), note("F#", 66, false)];
        let half_diminished = Chord::new(tpc_from_name("C#").unwrap(), Quality::HalfDiminishedSeventh);
        let proposed = |holds: f64| propose_resolutions(&slices, 0, &[holds]).contains(&half_diminished);
        assert_eq!([proposed(1.0), proposed(2.0)], [true, false]);
    }
}
