//! Proposes candidate chords from the notes of the slice where a segment would open,
//! and from the notes its dissonances resolve to.

use crate::engine::chord::hooks::ChordHook;
use crate::engine::decision::{Reason, fails};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::chord::ornament_figure::resolution;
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
                  No note resolves on a beat that states a whole triad \
                  over its root.",
        citations: &[
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 195 (suspensions almost always fall on accented beats, and their resolutions are \
                          almost always chord tones); p. 205 (appoggiaturas are as a rule accented and left by \
                          step)",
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
    resolutions_over_triad(slices, index, params, true)
}

/// Proposes, on a beat, the chords the beat's moving notes resolve into, with `over_triad` none where the notes on
/// the beat state a whole triad over its root (`states_root_triad`).
fn resolutions_over_triad(slices: &[Slice], index: usize, params: &[f64], over_triad: bool) -> Vec<Chord> {
    let slice = &slices[index];
    let resolved = || {
        is_on_beat(slice)?;
        has_several_lines(slice)?;
        let (bass, resolved) = moves(slices, index)?;
        if over_triad {
            states_no_triad(slice, bass)?;
        }
        Ok::<_, Unproposed>(resolved_into(&resolved, bass.tpc, params))
    };
    resolved().unwrap_or_default()
}

/// The chords the resolution proposer proposes at a slice without the test of a beat that states a triad over its
/// root, for the places where that test fires (`fires`).
pub fn loose_resolutions(slices: &[Slice], index: usize, params: &[f64]) -> Vec<Chord> {
    resolutions_over_triad(slices, index, params, false)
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

/// Tests whether a slice is a beat, where a suspension or appoggiatura resolves into a chord.
fn is_on_beat(slice: &Slice) -> Result<(), Unproposed> {
    fails(slice.metric_level < RESOLUTION_LEVEL, || Unproposed::NotOnBeat { level: slice.metric_level })
}

/// Tests whether more than one line sounds in a slice.
fn has_several_lines(slice: &Slice) -> Result<(), Unproposed> {
    fails(slice.is_single_line(), || Unproposed::SingleLine)
}

/// Tests whether an upper note moves by step within the look-ahead, and returns the bass with what `upper_resolutions`
/// returns.
fn moves(slices: &[Slice], index: usize) -> Result<(&SliceNote, Vec<Resolution>), Unproposed> {
    let slice = &slices[index];
    let Some(bass) = slice.bass() else { return Err(Unproposed::Silent) };
    let resolved = upper_resolutions(slices, index, bass);
    fails(resolved.iter().all(|(_, to)| to.is_none()), || {
        let mut upper = slice.notes.iter().filter(|n| n.midi != bass.midi);
        Unproposed::NothingResolves { at_edge: upper.any(|n| resolves_at_edge(slices, index, n)) }
    })?;
    Ok((bass, resolved))
}

/// Tests whether the notes on the beat state no whole triad over its root.
fn states_no_triad(slice: &Slice, bass: &SliceNote) -> Result<(), Unproposed> {
    fails(states_root_triad(slice, bass), || Unproposed::StatesTriad)
}

/// A pitch, with the pitch it moves to by step within the look-ahead, if it does.
type Resolution = (Tpc, Option<Tpc>);

/// Returns each upper note's pitch with the pitch it moves to by step within the look-ahead, if it does.
fn upper_resolutions(slices: &[Slice], index: usize, bass: &SliceNote) -> Vec<Resolution> {
    let upper = slices[index].notes.iter().filter(|n| n.midi != bass.midi);
    upper.map(|n| (n.tpc, resolution(slices, index, n).map(|(_, to)| to.tpc))).collect()
}

/// Returns the chords that hold the bass, at least two of the pitches sounding once each note that moves has
/// moved, and the pitches `HELD_RESOLUTIONS` asks for.
fn resolved_into(resolved: &[Resolution], bass: Tpc, params: &[f64]) -> Vec<Chord> {
    let held: Vec<Tpc> = match HELD_RESOLUTIONS.read(params) as u8 {
        0 => vec![bass],
        1 => resolved.iter().filter_map(|&(_, to)| to).chain([bass]).collect(),
        _ => once_resolved(resolved, bass),
    };
    let holds_all = |chord: &Chord| held.iter().all(|&p| chord.member_index(p).is_some());
    templates_of(once_resolved(resolved, bass)).into_iter().filter(holds_all).collect()
}

/// Returns the pitches sounding once each note that moves has moved, with the bass.
fn once_resolved(resolved: &[Resolution], bass: Tpc) -> Vec<Tpc> {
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
    /// `chord.propose_resolution`: nothing sounds.
    Silent,
    /// `chord.propose_resolution`: no upper note moves by step within the look-ahead. `at_edge` where one does at a
    /// slice that starts at the look-ahead's end as written but falls just past it as reckoned.
    NothingResolves { at_edge: bool },
    /// `chord.propose_resolution`: the notes once resolved, with the bass, do not make the chord.
    ResolvesElsewhere,
    /// `chord.propose_resolution`: the notes on the beat state a whole major or minor
    /// triad over its root.
    StatesTriad,
}

impl Reason for Unproposed {
    fn rule(&self) -> &'static str {
        match self {
            Unproposed::TooFewPitches { .. } => "propose.two_pitches",
            Unproposed::NotOnBeat { .. } => "propose.beat",
            Unproposed::SingleLine => "propose.several_lines",
            Unproposed::Silent | Unproposed::NothingResolves { .. } => "propose.resolves",
            Unproposed::ResolvesElsewhere => "propose.resolves_into",
            Unproposed::StatesTriad => "propose.states_triad",
        }
    }
}

/// Returns, for the proposer of any two pitches and that of a beat's resolutions, where it does not propose `chord` at
/// slice `index`, its rule's id and the tests it fails,
/// in the order it applies them; the resolution proposer's look-ahead is checked as well where the beat test fails.
/// `params` are the resolution proposer's.
pub fn unproposed(
    slices: &[Slice],
    index: usize,
    chord: Chord,
    params: &[f64],
) -> Vec<(&'static str, Vec<Unproposed>)> {
    let slice = &slices[index];
    let into_chord = moves(slices, index).and_then(|(bass, resolved)| {
        states_no_triad(slice, bass)?;
        let makes = resolved_into(&resolved, bass.tpc, params).contains(&chord);
        fails(!makes, || Unproposed::ResolvesElsewhere)
    });
    let resolution = [is_on_beat(slice), has_several_lines(slice), into_chord];
    let templates = has_two_pitches(chord, &distinct(slice.notes.iter().map(|n| n.tpc).collect()));
    let misses = [
        ("chord.propose_templates", templates.err().into_iter().collect::<Vec<_>>()),
        ("chord.propose_resolution", resolution.into_iter().filter_map(Result::err).collect()),
    ];
    misses.into_iter().filter(|(_, tests)| !tests.is_empty()).collect()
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
fn templates_of(pitches: Vec<Tpc>) -> Vec<Chord> {
    let pitches = distinct(pitches);
    let mut chords: Vec<Chord> = Vec::new();
    for &pitch in &pitches {
        for &quality in &QUALITIES {
            for interval in quality.template() {
                let chord = Chord::new(pitch - interval, quality);
                if has_two_pitches(chord, &pitches).is_ok() && !chords.contains(&chord) {
                    chords.push(chord);
                }
            }
        }
    }
    chords
}

/// Returns the pitches in order, each once.
fn distinct(mut pitches: Vec<Tpc>) -> Vec<Tpc> {
    pitches.sort();
    pitches.dedup();
    pitches
}

/// Tests whether a chord contains at least two of the pitches, each given once, or the only pitch when there is one.
fn has_two_pitches(chord: Chord, pitches: &[Tpc]) -> Result<(), Unproposed> {
    let matched = pitches.iter().filter(|&&p| chord.member_index(p).is_some()).count();
    let needed = pitches.len().min(2);
    fails(matched < needed.max(1), || Unproposed::TooFewPitches { matched, needed })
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
            crossed: vec![],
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
    /// m. 11: E minor holds the bass and two of those pitches, but not C♯ or A. The beat states B major over its
    /// root, so the proposer proposes nothing there; the tests of the pitches held read it without that test
    /// (`loose_resolutions`).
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
        assert!(propose_resolutions(&slices, 0, &[0.0]).is_empty());
        let proposed = |holds: f64| loose_resolutions(&slices, 0, &[holds]).contains(&e_minor);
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
        let proposed = |holds: f64| loose_resolutions(&slices, 0, &[holds]).contains(&half_diminished);
        assert_eq!([proposed(1.0), proposed(2.0)], [true, false]);
    }
}
