//! Scores how well the notes of a slice fit the chord of a reading.

use crate::engine::chord::hooks::{ChordHook, ChordSliceContext};
use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::rule::{Citation, Hook, Param, Principle, Rule, Topic};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::bass::arrival::is_arrival_figure;
use crate::rules::chord::nonchord_tone::{Motion, NonchordKind, NoteLine, nonchord_kind};
use crate::rules::chord::ornament_figure::{
    OrnamentFigure, is_approached_by_step, ornament_figure, resolution,
};
use crate::rules::chord::pedal::PedalTest;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, QUALITIES, Quality};

pub const RULES: &[Rule] = &[
    Rule {
        id: "chord.compatibility",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "Prefer chords whose members account for the sounding notes, valuing chord members in \
                  the order root, fifth, third, seventh. Each slice scores the mean value of its chord \
                  tones, times its duration. A note that makes a passing or neighboring figure off the \
                  beat, or a suspension, tied or struck again, judged from its own line and the metre \
                  before any chord is named, counts for less in that mean whatever the chord, so no \
                  chord gains by taking it in as a chord tone. Where only one pitch class sounds, as in a \
                  single line or a unison, the slice counts for less, since a line's pitches do not by \
                  themselves name its chords: the harmony already heard continues under it unless context \
                  decides otherwise.",
        citations: &[
            Citation { source: TEMPERLEY_2001, locator: "pp. 149–154 (HPR 1, Compatibility Rule)" },
            Citation {
                source: TEMPERLEY_2001,
                locator: "pp. 153–154 (HPR 4: ornamental tones are preferably metrically weak and followed by a step)",
            },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 186 (nonchord tones classed by how they are approached and left); p. 187 (a passing \
                          tone fills the space between two tones by step); p. 195 (a neighboring tone \
                          embellishes the tone heard before and after it); pp. 195–196 (a suspension is \
                          held from its preparation, tied to it or not, falls on an accented beat and \
                          resolves a second below; the bass only sometimes moves as it resolves)",
            },
            Citation {
                source: TEMPERLEY_2001,
                locator: "p. 160 (the pitches of a melody do not uniquely identify its chords; context decides)",
            },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 213 (nonchord tones in a melody alone can be named only arbitrarily)",
            },
            Citation {
                source: CAPLIN_2024,
                locator: "p. 468 (where the texture thins to a single line, the harmony before it continues to be prolonged)",
            },
        ],
        principles: &[
            Principle {
                about: "slice_notes",
                text: "The chord heard is the one whose notes account for most of what sounds, the root and fifth above all.",
                citation: 0,
                pages: "pp. 149–154",
            },
            Principle {
                about: "slice_notes.single_line",
                text: "A single line does not by itself name its chords: the harmony already heard goes on under it.",
                citation: 5,
                pages: "p. 468",
            },
        ],
        explainers: &[Explainer::ChordSlice(assess_compatibility)],
        default_weight: 1.0,
        params: &[
            THIRD_VALUE,
            FIFTH_VALUE,
            SEVENTH_VALUE,
            ENHARMONIC_SHARE,
            PASSING_DISCOUNT,
            SUSPENSION_DISCOUNT,
            RESTRUCK_DISCOUNT,
            LINE_WEIGHT,
            PEDAL_DISCOUNT,
            PEDAL_FROM_CHORD_TONE,
            PEDAL_ROOT_TEST,
        ],
        hooks: &[Hook::Chord(ChordHook::Slice(compatibility))],
    },
    Rule {
        id: "chord.ornamental_dissonance",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "A note outside the chord is heard as decoration when its own line (its part and voice) \
                  approaches and leaves it as one of the kinds of nonchord tone the sources define: a \
                  passing tone, neighboring tone, suspension (also embellished), retardation, appoggiatura, \
                  escape tone, incomplete neighbor, neighbor group, anticipation or pedal point, judged \
                  within two quarter notes. Such a note costs less where a note a step away is attacked in \
                  the next slice, as ornamental tones preferably are; a note that fits no kind costs in full \
                  even then, and so counts against the chord. Notes outside the chord cost more when they \
                  are attacked on a beat or held into a stronger beat (suspensions). A bass note outside \
                  the chord attacked on a strong beat costs more still: there the arriving bass is heard as \
                  the new harmony and the upper voices as its suspensions and appoggiaturas. So an upper \
                  note that has sounded since a strong beat where the bass arrived as a member of the \
                  chord, and that moves by step to a member of the chord within two quarter notes, costs as \
                  a resolved nonchord tone does. A pedal point is recognised only in a bass that the \
                  segment hears held from the chord before, where it began as a chord tone. \
                  An accented upper note struck together with every other voice, where the notes struck \
                  form a whole triad or seventh chord in root position or first inversion, keeps only part \
                  of the step's discount: struck so, it is as readily heard as a member of that chord.",
        citations: &[
            Citation { source: TEMPERLEY_2001, locator: "pp. 153–154 (HPR 4, Ornamental Dissonance Rule)" },
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 185–216 (nonchord tones)" },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 195 (suspensions almost always fall on accented beats)",
            },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "pp. 195–196 (a suspension is held after the other parts move to the next chord; \
                          the only common bass suspension, 2–3, is held, not attacked); p. 198 (the I chord \
                          begins as soon as the tonic is reached in the bass, under a suspension and a \
                          retardation, not a vii° or V7 over a pedal point); p. 211 (where the notes of V \
                          recur over the tonic in the bass, the upper notes are suspensions and retardations \
                          rather than the bass a pedal point or anticipation)",
            },
            Citation {
                source: BURSTEIN_STRAUS_2016,
                locator: "p. 285 (an accented embellishing tone, such as a suspension, may delay the full \
                          arrival of a harmony, which is complete only when it resolves)",
            },
            Citation {
                source: BURSTEIN_STRAUS_2016,
                locator: "pp. 289–290 (embellishing tones may create an apparent chord, to be labelled only \
                          where it is part of a stylistically normal progression)",
            },
            Citation {
                source: TEMPERLEY_2001,
                locator: "p. 220 (whether notes form a chord or are ornamental is often ambiguous, as with \
                          passing chords)",
            },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 133 (a triad in second inversion is much less stable, and is not heard as a \
                          chord in its own right as root-position and first-inversion triads are)",
            },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 185 (a tone may be a nonchord tone for only a portion of its duration); p. 186 \
                          (nonchord tones classed by how they are approached and left); p. 187 (a passing \
                          tone fills the space between two other tones, which may themselves be nonchord \
                          tones); p. 195 (neighboring tone; suspension, tied to its preparation or not); \
                          p. 197 (an embellished suspension reaches its resolution after other tones); p. 198 \
                          (retardation); pp. 205–206 (appoggiatura, approached by leap and left by step, from \
                          either direction); p. 207 (escape tone; neighbor group); pp. 208–209 (anticipation, \
                          approached by step or leap); pp. 210–211 (pedal point, which begins as a chord tone, \
                          may lie in an upper voice and may be struck again or contain rests)",
            },
            Citation {
                source: BURSTEIN_STRAUS_2016,
                locator: "p. 127 (a voice doubled in octaves enriches the texture without adding a voice); \
                          p. 128 (embellishing tones are classified by how they are approached and left); \
                          p. 133 (the incomplete neighbor tone, approached by step and left by leap, or \
                          approached by leap and left by step)",
            },
        ],
        principles: &[
            Principle {
                about: "nonchord_tone",
                text: "A note outside the chord is heard as decoration when it fits one of the usual figures, such as a passing note, a neighbour note or a suspension.",
                citation: 1,
                pages: "pp. 185–216",
            },
            Principle {
                about: "nonchord_tone.followed_by_step",
                text: "A note outside the chord that moves on by step, as passing and neighbour notes do, is easily heard as decoration.",
                citation: 0,
                pages: "pp. 153–154",
            },
            Principle {
                about: "nonchord_tone.not_followed_by_step",
                text: "Decorating notes are most readily heard as such when a note a step away follows them at once.",
                citation: 0,
                pages: "pp. 153–154",
            },
            Principle {
                about: "nonchord_tone.no_kind",
                text: "A note outside the chord is heard as decoration only when the way its own line comes to it and leaves it makes one of the kinds of nonchord tone; a note that makes none counts against the chord.",
                citation: 7,
                pages: "p. 186",
            },
            Principle {
                about: "nonchord_tone.passing_tone",
                text: "A passing tone is approached by step and left by step in the same direction, filling the space between two other tones.",
                citation: 7,
                pages: "pp. 186–187",
            },
            Principle {
                about: "nonchord_tone.neighboring_tone",
                text: "A neighboring tone steps away from a tone and steps back to it.",
                citation: 7,
                pages: "pp. 186, 195",
            },
            Principle {
                about: "nonchord_tone.suspension",
                text: "A suspension is held over, or struck again, from the tone before it and then falls by step.",
                citation: 7,
                pages: "pp. 186, 195",
            },
            Principle {
                about: "nonchord_tone.embellished_suspension",
                text: "A suspension may be embellished: other tones come between it and its resolution a step below.",
                citation: 7,
                pages: "p. 197",
            },
            Principle {
                about: "nonchord_tone.retardation",
                text: "A retardation is held over from the tone before it and then rises by step.",
                citation: 7,
                pages: "pp. 186, 198",
            },
            Principle {
                about: "nonchord_tone.appoggiatura",
                text: "An appoggiatura is reached by leap and left by step, from above or below.",
                citation: 7,
                pages: "pp. 205–206",
            },
            Principle {
                about: "nonchord_tone.escape_tone",
                text: "An escape tone is reached by step and left by leap in the other direction.",
                citation: 7,
                pages: "p. 207",
            },
            Principle {
                about: "nonchord_tone.incomplete_neighbor",
                text: "An incomplete neighbor is reached by step and left by leap, or reached by leap and left by step.",
                citation: 8,
                pages: "p. 133",
            },
            Principle {
                about: "nonchord_tone.neighbor_group",
                text: "A neighbor group decorates one tone with two notes, one on either side of it: the first steps away and leaps past the tone, and the second steps back to it.",
                citation: 7,
                pages: "p. 207",
            },
            Principle {
                about: "nonchord_tone.anticipation",
                text: "An anticipation, reached by step or by leap, sounds a note early and is then repeated.",
                citation: 7,
                pages: "pp. 208–209",
            },
            Principle {
                about: "nonchord_tone.pedal_point",
                text: "A pedal point begins as a chord tone and is held, or struck again, while the chords change around it.",
                citation: 7,
                pages: "p. 210",
            },
            Principle {
                about: "nonchord_tone.accented",
                text: "Decorating notes usually fall between the beats; one that falls on the beat draws more attention to itself.",
                citation: 0,
                pages: "pp. 153–154",
            },
            Principle {
                about: "nonchord_tone.arrival_figure",
                text: "A new chord begins as soon as the bass reaches a note of it; an upper note still sounding from the chord before is a suspension or retardation, and resolves by step into the new chord.",
                citation: 3,
                pages: "pp. 198, 211",
            },
            Principle {
                about: "nonchord_tone.struck_chord",
                text: "Notes struck together that form a whole chord in root position or first inversion \
                       may be heard as that chord rather than as decoration of another.",
                citation: 5,
                pages: "pp. 289–290",
            },
            Principle {
                about: "nonchord_tone.strong_bass",
                text: "A new bass note on a strong beat usually begins a new chord rather than decorating the old one: notes of the old chord held above it are suspensions or retardations, and the bass is not a pedal point or an anticipation.",
                citation: 3,
                pages: "pp. 198, 211",
            },
        ],
        explainers: &[Explainer::ChordSlice(assess_dissonance)],
        default_weight: 2.625,
        params: &[
            STEP_RESOLUTION,
            ACCENT,
            MIN_NOTES,
            BASS_ACCENT,
            BASS_LEVEL,
            DISSONANCE_PEDAL_DISCOUNT,
            DISSONANCE_PEDAL_FROM_CHORD_TONE,
            DISSONANCE_PEDAL_ROOT_TEST,
            STRUCK_TOGETHER,
        ],
        hooks: &[Hook::Chord(ChordHook::Slice(ornamental_dissonance))],
    },
];

/// The values of the third, fifth and seventh of the chord, against 1 for the root.
/// HPR 1 orders them root, fifth, third, seventh.
const THIRD_VALUE: Param = Param {
    index: 0,
    name: "third_value",
    default: 0.8,
    unit: "ratio to the root",
    provenance: "chosen: 4e0fbe2, round 1 (Temperley 2001, p. 149, gives the order root, fifth, third, seventh but no values); measured: sweeps/round7-constants.json, round 7 (0.6 / 0.7 / 0.85: tune full -0.37 / -0.17 / -0.00; kept)",
};
const FIFTH_VALUE: Param = Param {
    index: 1,
    name: "fifth_value",
    default: 0.9,
    unit: "ratio to the root",
    provenance: "chosen: 4e0fbe2, round 1 (Temperley 2001, p. 149, gives the order root, fifth, third, seventh but no values); measured: sweeps/round7-constants.json, round 7 (0.85 / 0.95 / 1: tune full -0.02 / -0.01 / -0.08; kept)",
};
const SEVENTH_VALUE: Param = Param {
    index: 2,
    name: "seventh_value",
    default: 0.5,
    unit: "ratio to the root",
    provenance: "chosen: 4e0fbe2, round 1 (Temperley 2001, p. 149, gives the order root, fifth, third, seventh but no values); measured: sweeps/round7-constants.json, round 7 (0.25 / 0.375 / 0.625 / 0.75: tune full -0.09 / -0.06 / -0.09 / -0.20; kept)",
};
/// The share of a chord tone's value earned by a note that matches it only enharmonically,
/// since the spelling disagrees.
const ENHARMONIC_SHARE: Param = Param {
    index: 3,
    name: "enharmonic_share",
    default: 0.5,
    unit: "ratio",
    provenance: "chosen: 4e0fbe2, round 1 (Temperley 2001, p. 149, scores spelled pitches); measured: sweeps/round7-constants.json, round 7 (0 / 0.25 / 0.75 / 1: tune full +0.01 / +0.02 / -0.02 / -0.03; kept)",
};

fn compatibility(context: &ChordSliceContext, params: &[f64]) -> f32 {
    assess_compatibility(context, params, &mut Silent)
}

/// The names of chord members by index, in the order root, third, fifth, seventh.
const MEMBER_NAMES: [&str; 4] = ["root", "third", "fifth", "seventh"];

/// Scores a slice as `compatibility` does, and records each note as the chord member it counts as,
/// or as a nonchord tone, with the ornamental figure that lowers its weight.
#[track_caller]
pub fn assess_compatibility<R: Recorder>(
    context: &ChordSliceContext,
    params: &[f64],
    recorder: &mut R,
) -> f32 {
    crate::engine::unscored::touched("chord compatibility score");
    let notes = &context.slice.notes;
    if notes.is_empty() {
        return 0.0;
    }
    let chord = context.chord;
    let (third, fifth, seventh) =
        (THIRD_VALUE.read(params), FIFTH_VALUE.read(params), SEVENTH_VALUE.read(params));
    let member_values = [1.0, third as f32, fifth as f32, seventh as f32];
    let enharmonic_share = ENHARMONIC_SHARE.read(params) as f32;
    let value =
        |note: &SliceNote| match (chord.member_index(note.tpc), chord.member_index_enharmonic(note.tpc)) {
            (Some(member), _) => member_values[member],
            (None, Some(member)) => member_values[member] * enharmonic_share,
            (None, None) => 0.0,
        };
    let discounts =
        (PASSING_DISCOUNT.read(params), SUSPENSION_DISCOUNT.read(params), RESTRUCK_DISCOUNT.read(params));
    let pedal = PedalTest::read(PEDAL, params);
    let weight = |n: &SliceNote| structural_weight(context, n, discounts) * pedal.weight(context, n);
    let weights: Vec<f32> = notes.iter().map(weight).collect();
    let total: f32 = weights.iter().sum();
    let duration = context.slice.duration as f32 * line_weight(context.slice, params);
    let score = if total <= 0.0 {
        notes.iter().map(value).sum::<f32>() / notes.len() as f32 * duration
    } else {
        notes.iter().zip(&weights).map(|(n, w)| value(n) * w).sum::<f32>() / total * duration
    };
    if R::ON {
        let mut finding = Finding::new("slice_notes", score).at(context.index).condition_if(
            context.slice.is_single_line(),
            "single_line",
            Bears::Neither,
        );
        for (index, note) in notes.iter().enumerate() {
            let member = chord.member_index_enharmonic(note.tpc);
            let role = member.map_or("nonchord", |m| MEMBER_NAMES[m]);
            finding = finding.note(context.index, index, role);
            let figure = ornament_figure(context.slices, context.index, note);
            finding = finding.condition_if(
                member.is_some() && figure.is_some(),
                "chord_tone_in_figure",
                Bears::Neither,
            );
        }
        recorder.record(finding);
    }
    score
}

/// The share of a slice's evidence counted when only one pitch class sounds, as in a single line or a unison.
const LINE_WEIGHT: Param = Param {
    index: 7,
    name: "line_weight",
    default: 0.5,
    unit: "ratio",
    provenance: "measured: r25-line-evidence, round 25 (Temperley 2001, p. 160, and Kostka, Payne and Almén 2023, p. 213, say a line alone does not name its chords but give no value; 0.75 / 0.5 / 0.25: tune chord +0.01 / +0.11 / +0.15, full +0.01 / +0.03 / +0.09 against round25 at 62aeeb9; 0.5 kept: its chord interval, +0.02 to +0.22, excludes zero, and at 0.25 variations_and_grounds loses 1.95 full)",
};

/// The share of a pedal note's evidence set aside for a chord that leaves it out.
const PEDAL_DISCOUNT: Param = Param {
    index: 8,
    name: "pedal_discount",
    default: 0.0,
    unit: "ratio",
    provenance: "measured: r28-pedal, round 28 (Kostka, Payne and Almén 2023, p. 210: a pedal point becomes a nonchord tone as the harmonies above it change; with both switches on, 1 / 0.5: tune full -0.07 / +0.01, chord -0.05 / +0.02, neither interval excluding zero above it, against runs/round28/base3.json; 0, off, kept)",
};
/// Whether a held bass is heard as a pedal only where it began as a member of the first chord over it (1) or always (0).
const PEDAL_FROM_CHORD_TONE: Param = Param {
    index: 9,
    name: "pedal_from_chord_tone",
    default: 1.0,
    unit: "switch",
    provenance: "chosen: r28-pedal, round 28 (Kostka, Payne and Almén 2023, p. 210: a pedal point begins as a chord tone)",
};
/// Whether a held bass that completes the chord above it as its root is heard as that root rather than as a pedal.
const PEDAL_ROOT_TEST: Param = Param {
    index: 10,
    name: "pedal_root_test",
    default: 1.0,
    unit: "switch",
    provenance: "chosen: r28-pedal, round 28 (Kostka, Payne and Almén 2023, p. 210: a pedal point becomes a nonchord tone; a held root under its chord's upper notes does not)",
};
const PEDAL: [Param; 3] = [PEDAL_DISCOUNT, PEDAL_FROM_CHORD_TONE, PEDAL_ROOT_TEST];
const DISSONANCE_PEDAL_DISCOUNT: Param = Param { index: 5, ..PEDAL_DISCOUNT };
const DISSONANCE_PEDAL_FROM_CHORD_TONE: Param = Param { index: 6, ..PEDAL_FROM_CHORD_TONE };
const DISSONANCE_PEDAL_ROOT_TEST: Param = Param { index: 7, ..PEDAL_ROOT_TEST };
const DISSONANCE_PEDAL: [Param; 3] =
    [DISSONANCE_PEDAL_DISCOUNT, DISSONANCE_PEDAL_FROM_CHORD_TONE, DISSONANCE_PEDAL_ROOT_TEST];

/// Returns the share of a slice's evidence that counts: `LINE_WEIGHT` where one pitch class sounds, and 1 otherwise.
fn line_weight(slice: &Slice, params: &[f64]) -> f32 {
    if slice.is_single_line() { LINE_WEIGHT.read(params) as f32 } else { 1.0 }
}

/// Returns how much a note counts as evidence for any chord: 1 less the discount of the ornamental figure
/// it makes in its own melodic context, or 1 if it makes none.
fn structural_weight(
    context: &ChordSliceContext,
    note: &SliceNote,
    (passing, suspension, restruck): (f64, f64, f64),
) -> f32 {
    if passing == 0.0 && suspension == 0.0 && restruck == 0.0 {
        return 1.0;
    }
    match ornament_figure(context.slices, context.index, note) {
        Some(OrnamentFigure::Passing) => 1.0 - passing as f32,
        Some(OrnamentFigure::Suspension) => 1.0 - suspension as f32,
        Some(OrnamentFigure::RestruckSuspension) => 1.0 - restruck as f32,
        None => 1.0,
    }
}

/// The share of a note's evidence removed when it is judged a passing or neighbor tone
/// from its own melodic context, before any chord is named.
const PASSING_DISCOUNT: Param = Param {
    index: 4,
    name: "passing_discount",
    default: 0.3,
    unit: "ratio",
    provenance: "measured: r20-structural, round 20 (at suspension_discount 1, 0.3 / 0.4 / 0.5 / 0.6: tune full +0.06 / +0.05 / +0.05 / +0.06, chord +0.09 / +0.08 / +0.09 / +0.08, hard-class root +0.30 / +0.32 / +0.34 / +0.35 against runs/round20/base.json; 0.3 kept for its full interval, +0.01 to +0.12)",
};
/// The share of a note's evidence removed when it is judged a suspension from its own context.
const SUSPENSION_DISCOUNT: Param = Param {
    index: 5,
    name: "suspension_discount",
    default: 1.0,
    unit: "ratio",
    provenance: "measured: r20-structural, round 20 (at passing_discount 0.4, 0.75 / 1: tune full +0.05 / +0.05, chord +0.08 / +0.08, hard-class root +0.28 / +0.32; alone, 0.5 / 1: hard-class root +0.01 / +0.12, against runs/round20/base.json; 1 kept)",
};
/// The share of a note's evidence removed when it is judged a suspension struck again rather than tied.
/// A chord tone repeated into the next chord can make the same figure, so it may count for more than a tied one.
const RESTRUCK_DISCOUNT: Param = Param {
    index: 6,
    name: "restruck_discount",
    default: 0.75,
    unit: "ratio",
    provenance: "measured: r20-structural2, round 20 (0.5 / 0.6 / 0.75 / 0.9 / 1: tune full +0.02 / +0.03 / +0.03 / +0.03 / +0.03, chord +0.02 / +0.02 / +0.03 / +0.02 / +0.02, hard-class root +0.04 / +0.05 / +0.07 / +0.08 / +0.12 against r20-structural; 0.75 kept: its chord and full eq intervals, +0.01 to +0.04 and +0.01 to +0.06, exclude zero, and its hard-class root gain exceeds that of 0.5 or 0.6; at 0.9 and 1 the chord interval reaches zero)",
};

/// Returns minus the mean cost of the slice's non-chord tones, times the slice's duration.
/// The mean is taken over at least `MIN_NOTES` notes.
fn ornamental_dissonance(context: &ChordSliceContext, params: &[f64]) -> f32 {
    assess_dissonance(context, params, &mut Silent)
}

/// Scores a slice as `ornamental_dissonance` does, and records each nonchord tone with the conditions
/// that set its cost and the note a step away that follows it, if any.
#[track_caller]
pub fn assess_dissonance<R: Recorder>(context: &ChordSliceContext, params: &[f64], recorder: &mut R) -> f32 {
    crate::engine::unscored::touched("chord dissonance score");
    let notes = &context.slice.notes;
    if notes.is_empty() {
        return 0.0;
    }
    let chord = context.chord;
    let pedal = PedalTest::read(DISSONANCE_PEDAL, params);
    let is_ornamental = |note: &&SliceNote| chord.member_index_enharmonic(note.tpc).is_none();
    let heard: f32 = notes.iter().map(|n| pedal.weight(context, n)).sum();
    let count = f64::from(heard).max(MIN_NOTES.read(params));
    let scale = context.slice.duration as f32 / count as f32;
    let note_cost = |n: &SliceNote, explanation: &Explanation| {
        dissonance_cost(n, context.slice, explanation.is_discounted(), params)
            * struck_together(context, n, params)
            * pedal.weight(context, n)
    };
    let mut cost = 0.0;
    for (index, note) in notes.iter().enumerate().filter(|(_, n)| is_ornamental(n)) {
        let explanation = explain(context, note, params, R::ON);
        let amount = note_cost(note, &explanation);
        cost += amount;
        if R::ON {
            recorder.record(nonchord_finding(context, (index, note), &explanation, params, -amount * scale));
        }
    }
    -cost / count as f32 * context.slice.duration as f32
}

/// How a nonchord tone is heard as decoration: the kind of nonchord tone its line makes, whether a note a step
/// away follows it in the next slice, and whether it resolves into the chord over a bass that has just arrived.
struct Explanation {
    /// The note's line, where it was needed.
    line: Option<NoteLine>,
    kind: Option<NonchordKind>,
    followed_by_step: bool,
    arrival_figure: bool,
}

impl Explanation {
    /// Returns whether the note's cost takes the discount of a resolved nonchord tone: where it is a nonchord
    /// tone of a named kind closely followed by a step, or an upper note over an arriving bass that resolves by
    /// step into the chord.
    fn is_discounted(&self) -> bool {
        self.arrival_figure || (self.kind.is_some() && self.followed_by_step)
    }
}

/// Judges a nonchord tone. The note's line is followed only where the kind can change its cost, or where `full`
/// asks for the whole judgement, as a finding does.
fn explain(context: &ChordSliceContext, note: &SliceNote, params: &[f64], full: bool) -> Explanation {
    let followed_by_step = is_followed_by_step(note, context.next_slice);
    let level = BASS_LEVEL.read(params) as u8;
    let arrival_figure = is_arrival_figure(context.slices, context.index, note, context.chord, level);
    let needs_line = full || (followed_by_step && !arrival_figure);
    let line = needs_line.then(|| NoteLine::of(context.slices, context.index, note));
    let kind = line.as_ref().and_then(|line| nonchord_kind(context, line));
    Explanation { line, kind, followed_by_step, arrival_figure }
}

/// Describes a nonchord tone as `assess_dissonance` judged it, with the note its line moves to next.
/// The kind it makes is named where it makes one, and the arrival figure only where it makes none.
fn nonchord_finding(
    context: &ChordSliceContext,
    (index, note): (usize, &SliceNote),
    explanation: &Explanation,
    params: &[f64],
    amount: f32,
) -> Finding {
    let mut finding = Finding::new("nonchord_tone", amount)
        .at(context.index)
        .note(context.index, index, "nonchord")
        .condition_if(note.attacked, "attacked", Bears::Neither);
    finding = match explanation.kind {
        Some(kind) => finding.condition(kind.name(), Bears::For),
        None if explanation.arrival_figure => finding.condition("arrival_figure", Bears::For),
        None => finding.condition("no_kind", Bears::Against),
    };
    let unresolved = explanation.kind.is_some() && !explanation.is_discounted();
    finding = finding
        .condition_if(explanation.followed_by_step, "followed_by_step", Bears::For)
        .condition_if(unresolved, "not_followed_by_step", Bears::Against)
        .condition_if(is_accented(note, context.slice), "accented", Bears::Against)
        .condition_if(is_strong_bass(note, context.slice, params), "strong_bass", Bears::Against)
        .condition_if(is_struck_chord(context, note), "struck_chord", Bears::Against);
    let Some(line) = &explanation.line else { return finding };
    let is_step = matches!(line.departure(), Motion::Step(_));
    match line.next_at {
        Some((slice, next)) => finding.note(slice, next, if is_step { "step_to" } else { "moves_to" }),
        None => finding,
    }
}

/// Returns why a sounding note contradicts the context's chord, if it does: it is not a member of the chord and is
/// not heard as decoration of it. A note is decoration where it makes a passing, neighboring or suspended
/// figure judged from its own line (`ornament_figure`), where it is followed by a step or resolves into the
/// chord over an arriving bass, as `ornamental_dissonance` discounts it, or where it is a bass held on from
/// before, as a pedal is. A bass struck on a strong beat, and an accented note struck with every other voice
/// into a whole chord of its own, are heard as the harmony rather than as decoration (Burstein and Straus
/// 2016, pp. 285, 289–290), so they contradict a chord they are not members of even where they move on by step.
/// The parameters are `ornamental_dissonance`'s defaults.
/// The reason is `strong_bass` or `struck_chord` for those notes, `resolves_later` for a note that moves by step
/// only later within the look-ahead, `approached_by_step` for one approached by step and not left by step, and
/// `unresolved` for the rest.
pub fn contradiction(context: &ChordSliceContext, note: &SliceNote) -> Option<&'static str> {
    if context.chord.member_index_enharmonic(note.tpc).is_some() {
        return None;
    }
    let slice = context.slice;
    let is_bass = slice.bass().is_some_and(|bass| std::ptr::eq(bass, note));
    if is_bass && !note.attacked {
        return None;
    }
    if ornament_figure(context.slices, context.index, note).is_some() {
        return None;
    }
    let params = RULES[1].default_params();
    if is_strong_bass(note, slice, &params) {
        return Some("strong_bass");
    }
    if is_struck_chord(context, note) {
        return Some("struck_chord");
    }
    if is_followed_or_arrives(context, note, &params) {
        return None;
    }
    let (slices, index) = (context.slices, context.index);
    if resolution(slices, index, note).is_some() {
        return Some("resolves_later");
    }
    if is_approached_by_step(slices, index, note) {
        return Some("approached_by_step");
    }
    Some("unresolved")
}

/// Cost factor for a nonchord tone followed by a note a step away, as in passing and neighbor figures.
const STEP_RESOLUTION: Param = Param {
    index: 0,
    name: "step_resolution",
    default: 0.3,
    unit: "ratio",
    provenance: "chosen: 4e0fbe2, round 1 (Temperley 2001, p. 153, prefers ornamental tones followed by a step but gives no value); measured: sweeps/round7-constants.json, round 7 (0.15 / 0.225 / 0.45 / 0.6: tune full -0.05 / -0.07 / -0.19 / -0.37; kept)",
};
/// Cost factor for a nonchord tone on a beat.
const ACCENT: Param = Param {
    index: 1,
    name: "accent",
    default: 1.5,
    unit: "ratio",
    provenance: "chosen: 4e0fbe2, round 1 (Temperley 2001, p. 154, prefers metrically weak ornamental tones but gives no value); measured: sweeps/round7-constants.json, round 7 (1 / 1.25 / 2 / 3: tune full -0.31 / -0.13 / -0.06 / -0.27; kept)",
};
/// The fewest notes a slice's cost is shared among, so that a melody note outside the chord,
/// sounding alone, costs no more than one of two notes.
const MIN_NOTES: Param = Param {
    index: 2,
    name: "min_notes",
    default: 2.0,
    unit: "notes",
    provenance: "measured: r9-min-notes, round 9 (1 / 2 / 2.5 / 3: tune full +0.00 / +0.10 / +0.09 / +0.11 against runs/round9/base2.json; 2 kept, its gain lying in frames where one pitch class sounds alone)",
};

/// Cost factor for a nonchord tone in the bass attacked on a strong beat, on top of `ACCENT`.
const BASS_ACCENT: Param = Param {
    index: 3,
    name: "bass_accent",
    default: 1.5,
    unit: "ratio",
    provenance: "measured: r14-downbeat, round 14 (Kostka, Payne and Almén 2023, pp. 195–196, 211, treat an arriving bass as harmonic but give no value; 1.25 / 1.5 / 2 / 3 / 4: tune full +0.04 / +0.07 / +0.04 / +0.02 / +0.00 and chord +0.07 / +0.11 / +0.11 / +0.11 / +0.12 against runs/round14/base.json; 1.5 kept)",
};
/// The weakest metric level at which an attacked bass nonchord tone takes `BASS_ACCENT`.
const BASS_LEVEL: Param = Param {
    index: 4,
    name: "bass_level",
    default: 3.0,
    unit: "metric level",
    provenance: "chosen: r14-downbeat, round 14 (half bar and downbeat: on other beats most moves of the bass the engine holds through are held through by the analysts too); measured: r14-downbeat, round 14 (at bass_accent 1.5, 2 / 4: tune full +0.06 / +0.05, chord +0.14 / +0.08, offered -0.10 / -0.03 against +0.07, +0.11, -0.03 at 3; 3 kept)",
};

fn dissonance_cost(note: &SliceNote, slice: &Slice, discounted: bool, params: &[f64]) -> f32 {
    let resolution = if discounted { STEP_RESOLUTION.read(params) as f32 } else { 1.0 };
    let accent = if is_accented(note, slice) { ACCENT.read(params) as f32 } else { 1.0 };
    let bass = if is_strong_bass(note, slice, params) { BASS_ACCENT.read(params) as f32 } else { 1.0 };
    resolution * accent * bass
}

/// Returns whether a nonchord tone resolves by step: in the next slice, or, as a suspension or appoggiatura
/// over a bass that has just arrived on a strong beat as a member of the chord, into the chord within the look-ahead.
/// The fit trial's test (`contradiction`) judges decoration so.
fn is_followed_or_arrives(context: &ChordSliceContext, note: &SliceNote, params: &[f64]) -> bool {
    let level = BASS_LEVEL.read(params) as u8;
    is_followed_by_step(note, context.next_slice)
        || is_arrival_figure(context.slices, context.index, note, context.chord, level)
}

/// Cost factor for an accented upper note struck together with every other voice, where the notes struck
/// form a whole chord in root position or first inversion (see `is_struck_chord`).
const STRUCK_TOGETHER: Param = Param {
    index: 8,
    name: "struck_together",
    default: 2.0,
    unit: "ratio",
    provenance: "trial: r50 (against main, with omitted-seventh parents beside the beam, both experts' \
                 chords offered where they differ on tune: 1.5 +0.52, 2 +0.46 [+0.23,+0.75], 2.5 +0.30; \
                 2 kept for the larger acceptable gain, +0.09 [+0.05,+0.13])",
};

/// Returns `STRUCK_TOGETHER` for a note `is_struck_chord` accepts, and 1 otherwise.
fn struck_together(context: &ChordSliceContext, note: &SliceNote, params: &[f64]) -> f32 {
    if is_struck_chord(context, note) { STRUCK_TOGETHER.read(params) as f32 } else { 1.0 }
}

/// Returns whether a note is accented, attacked above the bass with every other voice, three or more,
/// and followed by a step, where the notes struck form a whole chord in root position or first inversion.
fn is_struck_chord(context: &ChordSliceContext, note: &SliceNote) -> bool {
    let slice = context.slice;
    let is_bass = slice.bass().is_some_and(|bass| std::ptr::eq(bass, note));
    note.attacked
        && !is_bass
        && is_accented(note, slice)
        && slice.is_struck_together(3)
        && is_followed_by_step(note, context.next_slice)
        && forms_stable_chord(slice)
}

/// Returns whether the slice's notes, three pitch classes or more, are all members of one triad
/// or seventh chord rooted on one of them that sounds its root and third and has its root or third in the bass.
fn forms_stable_chord(slice: &Slice) -> bool {
    let pcs: std::collections::BTreeSet<u8> = slice.notes.iter().map(|n| pitch_class(n.tpc)).collect();
    let bass = slice.bass().map(|n| pitch_class(n.tpc));
    if pcs.len() < 3 {
        return false;
    }
    let fits = |root: Tpc, quality: Quality| {
        let members: Vec<u8> = Chord::new(root, quality).members().map(pitch_class).collect();
        pcs.iter().all(|pc| members.contains(pc))
            && pcs.contains(&members[0])
            && pcs.contains(&members[1])
            && (bass == Some(members[0]) || bass == Some(members[1]))
    };
    let qualities = QUALITIES[..10].iter();
    slice.notes.iter().any(|n| qualities.clone().any(|&q| fits(n.tpc, q)))
}

/// Returns whether the note is the lowest of a slice of more than one pitch class
/// and is attacked on a beat at least as strong as `BASS_LEVEL`.
fn is_strong_bass(note: &SliceNote, slice: &Slice, params: &[f64]) -> bool {
    let is_bass = slice.bass().is_some_and(|bass| std::ptr::eq(bass, note));
    let is_strong = f64::from(slice.metric_level) >= BASS_LEVEL.read(params);
    is_bass && note.attacked && is_strong && !slice.is_single_line()
}

/// Returns whether a note attacked in the next slice lies a step from this one.
/// Notes held into the next slice are not a resolution.
fn is_followed_by_step(note: &SliceNote, next: Option<&Slice>) -> bool {
    let is_step = |other: &SliceNote| other.attacked && (1..=2).contains(&(other.midi - note.midi).abs());
    next.is_some_and(|n| n.notes.iter().any(is_step))
}

/// Returns whether the note is attacked on a beat or held into a beat stronger than its onset,
/// as a suspension is.
fn is_accented(note: &SliceNote, slice: &Slice) -> bool {
    let is_suspended = !note.attacked && slice.metric_level > note.onset_level;
    slice.metric_level >= 2 && (note.attacked || is_suspended)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(midi: i32, attacked: bool, onset_level: u8) -> SliceNote {
        SliceNote { tpc: 0, midi, attacked, part: 0, voice: 1, melody: false, onset_level }
    }

    fn slice(notes: Vec<SliceNote>, metric_level: u8) -> Slice {
        Slice {
            start: 0.0,
            duration: 1.0,
            notes,
            measure: 0,
            metric_level,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    #[test]
    fn a_single_line_counts_for_the_line_weight() {
        let line = slice(vec![note(61, true, 0), note(73, true, 0)], 0);
        assert_eq!(line_weight(&line, &RULES[0].default_params()), 0.5);
    }

    #[test]
    fn a_slice_of_two_pitch_classes_counts_in_full() {
        let interval = slice(vec![note(60, true, 0), SliceNote { tpc: 4, ..note(64, true, 0) }], 0);
        assert_eq!(line_weight(&interval, &RULES[0].default_params()), 1.0);
    }

    #[test]
    fn a_step_to_an_attacked_note_discounts_the_cost() {
        let next = slice(vec![note(60, true, 0)], 0);
        let resolves = is_followed_by_step(&note(62, true, 0), Some(&next));
        let cost =
            dissonance_cost(&note(62, true, 0), &slice(vec![], 0), resolves, &RULES[1].default_params());
        assert_eq!(cost, 0.3);
    }

    #[test]
    fn a_step_to_a_held_note_is_no_resolution() {
        let next = slice(vec![note(60, false, 0)], 0);
        assert!(!is_followed_by_step(&note(62, true, 0), Some(&next)));
    }

    /// Scores the bass of a slice whose upper note is spelled differently, so that the texture is not a single line.
    fn bass_cost(bass: SliceNote, metric_level: u8) -> f32 {
        let upper = SliceNote { tpc: 4, ..note(64, true, metric_level) };
        let slice = slice(vec![bass, upper], metric_level);
        dissonance_cost(&slice.notes[0], &slice, false, &RULES[1].default_params())
    }

    #[test]
    fn an_attacked_bass_on_a_downbeat_costs_the_bass_accent_too() {
        assert_eq!(bass_cost(note(48, true, 4), 4), 2.25);
    }

    #[test]
    fn a_held_bass_on_a_downbeat_costs_only_the_accent() {
        assert_eq!(bass_cost(note(48, false, 2), 4), 1.5);
    }

    #[test]
    fn an_attacked_bass_on_an_ordinary_beat_costs_only_the_accent() {
        assert_eq!(bass_cost(note(48, true, 2), 2), 1.5);
    }

    #[test]
    fn a_suspension_counts_as_accented() {
        assert!(is_accented(&note(62, false, 1), &slice(vec![], 4)));
    }

    #[test]
    fn a_note_held_into_a_weaker_beat_is_unaccented() {
        assert!(!is_accented(&note(62, false, 4), &slice(vec![], 2)));
    }

    /// Returns three eighth-note slices over a held C in the bass: the upper voice sounds `first` (or rests),
    /// then F, then G.
    fn line_to_g(first: Option<(i32, i32)>) -> Vec<Slice> {
        let upper = |midi: i32, tpc: i32| SliceNote { tpc, midi, voice: 1, ..note(midi, true, 1) };
        let bass = |attacked: bool| SliceNote { voice: 2, ..note(48, attacked, 4) };
        let at = |start: f64, notes: Vec<SliceNote>| Slice { start, duration: 0.5, ..slice(notes, 1) };
        vec![
            at(0.0, [bass(true)].into_iter().chain(first.map(|(midi, tpc)| upper(midi, tpc))).collect()),
            at(0.5, vec![bass(false), upper(65, -1)]),
            at(1.0, vec![bass(false), upper(67, 1)]),
        ]
    }

    /// Returns whether F, in the second slice, takes the discount of a resolved nonchord tone against C major.
    fn is_f_discounted(slices: &[Slice]) -> bool {
        let context = ChordSliceContext::at(slices, 1, Chord::new(0, Quality::Major), false);
        explain(&context, &slices[1].notes[1], &RULES[1].default_params(), false).is_discounted()
    }

    #[test]
    fn a_passing_tone_followed_by_a_step_takes_the_discount() {
        assert!(is_f_discounted(&line_to_g(Some((64, 4)))));
    }

    #[test]
    fn a_note_after_silence_followed_by_a_step_makes_no_kind_and_takes_no_discount() {
        assert!(!is_f_discounted(&line_to_g(None)));
    }
}
