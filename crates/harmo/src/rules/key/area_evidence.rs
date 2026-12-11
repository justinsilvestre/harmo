//! A rule that judges a key area by the evidence heard in it that the music has moved to its key.

use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::KeyTransitionContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::model::Reading;
use crate::engine::provisional::share_param;
use crate::engine::rule::{Citation, Hook, Param, Principle, Rule, Topic};
use crate::memory::key::{KeyHeld, KeyMemory};
use crate::pitch::tpc_name;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023};
use crate::score::slicing::Slice;
use crate::theory::diatonic::is_diatonic;

pub const RULES: &[Rule] = &[Rule {
    id: "key.area_evidence",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer key areas that the music heard in them establishes. Four kinds of evidence show \
              that the music has moved to a key rather than briefly tonicized it: the key's tonic \
              chord, in any inversion; a cadence in it (a root-position V–I whose tonic arrives on a \
              strong beat, counted once the tonic chord has been heard through, a cadential six-four \
              resolving to V, or a phrase ending within the area); a chord that the key before lacks; \
              and the time spent in it, counted in full after four measures of common time. Each \
              kind missing costs a quarter of the weight. While the area is held, a share of the cost \
              of what is missing counts, and it is repaid as the evidence is heard; leaving the area \
              charges in full what is still missing. The piece's first area needs no cadence and no \
              chord of its own, since the opening establishes the home key.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (a cadential I64–V or V/V in the new key, the length of time spent in it and the consistent use of accidentals that distinguish it from the first key, among the factors that may convince a listener of a modulation)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 374 (a tonicization treats a harmony other than I briefly as a tonic; a modulation is long and substantial and, most importantly, confirmed with a cadence)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 588, 591 (a modulation's new tonic is confirmed by cadential function; a tonicized region does not receive cadential confirmation)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 152 (the I chord has a Tonic function and establishes tonal repose)",
        },
    ],
    principles: &[
        Principle {
            about: "area_entered",
            text: "A passage has moved to a new key once the music establishes it: its tonic, a cadence in it, notes that the key before lacks and time spent in it. Until then, the turn may be only a tonicization within the key before.",
            citation: 0,
            pages: "p. 299",
        },
        Principle {
            about: "evidence_heard",
            text: "The tonic of a new key, a cadence in it and notes that the key before lacks each help convince the listener that the music has moved to it.",
            citation: 0,
            pages: "p. 299",
        },
        Principle {
            about: "area_left",
            text: "A brief turn to a key that no cadence confirms is better heard as a tonicization within the surrounding key.",
            citation: 1,
            pages: "p. 374",
        },
    ],
    explainers: &[Explainer::KeyTransition(assess_area_evidence)],
    default_weight: 1.5,
    params: &[ESTABLISHED, STRONG_BEAT, PROVISIONAL_SHARE],
    hooks: &[Hook::Key(KeyHook::Transition(area_evidence))],
}];

/// The time in a key area that counts in full as evidence for it.
const ESTABLISHED: Param = Param {
    index: 0,
    name: "established",
    default: 16.0,
    unit: "quarter notes",
    provenance: "chosen: four measures of common time, as for the time spent in a key since 4e0fbe2, round 1 (Kostka, Payne and Almén 2023, p. 299, name the time spent in the new key but give no length); measured: branch consolidate-keyarea (at share 0.5, 4 / 8 against 16 lose acceptable readings in The Well-Tempered Clavier, 12 offers more phrase endings that no label accounts for in the Beethoven sonatas, and 24 loses the experts' shared reading on tune)",
};

/// The weakest metric level on which a cadential tonic may arrive (3 = mid-measure in duple meters).
pub const STRONG_BEAT: Param = Param {
    index: 1,
    name: "strong_beat",
    default: 3.0,
    unit: "metric level",
    provenance: "chosen: 1a69a17, round 4, as key.cadential_confirmation has it; measured: sweeps/round7-constants.json, round 7 (2 / 4: tune full +0.01 / -0.05; kept)",
};

/// The share of the cost of the missing evidence counted while the area is held.
const PROVISIONAL_SHARE: Param = share_param(
    2,
    0.4,
    "measured: branch consolidate-keyarea (no source says when missing evidence should cost; at weight 1.5, 0.45 / 0.5 / 0.6 against 0.4 hear fewer poor keys on tune but offer more phrase endings that no label accounts for in the Beethoven sonatas, and 0.35 / 0.7 lose the experts' shared reading on tune)",
);

/// The number of kinds of evidence, each costing an equal share of the weight when missing.
const KINDS: f64 = 4.0;

/// The evidence heard for a key area.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Evidence {
    tonic: bool,
    cadence: bool,
    own_chord: bool,
    /// The time heard in the area, in quarter notes.
    time: f64,
}

impl Evidence {
    /// Returns the evidence for the area held in `memory` as a segment opens on `slice`,
    /// with what the segment's reading `next` adds, if it is heard in the area.
    /// A cadence counts once its tonic's segment has closed, from the memory.
    fn of(
        memory: &KeyMemory,
        next: Option<&Reading>,
        slices: &[Slice],
        slice: &Slice,
        strong_beat: u8,
    ) -> Evidence {
        let held = memory.held;
        let mut evidence = Evidence {
            tonic: held.tonic_heard,
            cadence: held.opens_piece || held.confirmation(slices, slice, strong_beat).is_some(),
            own_chord: held.before.is_none() || held.own_chord_heard,
            time: held.heard,
        };
        if let Some(next) = next {
            evidence.tonic |= is_tonic(next);
            evidence.own_chord |= is_own_chord(next, &held);
        }
        evidence
    }

    /// Returns the evidence for the piece's first area as it opens with `next`.
    fn opening(next: &Reading) -> Evidence {
        Evidence { tonic: is_tonic(next), cadence: true, own_chord: true, time: 0.0 }
    }

    /// Returns the share of the evidence missing, from 0 to 1.
    fn missing(&self, established: f64) -> f32 {
        let heard = [self.tonic, self.cadence, self.own_chord].iter().filter(|&&heard| heard).count() as f64;
        (1.0 - (heard + (self.time / established).min(1.0)) / KINDS) as f32
    }

    /// Records which kinds of evidence have been heard for the area, and which have not.
    fn conditions(&self, finding: Finding, established: f64) -> Finding {
        let bears = |heard: bool| if heard { Bears::For } else { Bears::Against };
        finding
            .value("time", self.time)
            .condition(if self.tonic { "tonic" } else { "no_tonic" }, bears(self.tonic))
            .condition(if self.cadence { "cadence" } else { "no_cadence" }, bears(self.cadence))
            .condition(if self.own_chord { "own_chord" } else { "no_own_chord" }, bears(self.own_chord))
            .condition_if(self.time >= established, "lasted", Bears::For)
    }
}

/// Reports whether a reading is the tonic chord of its key, in any inversion.
fn is_tonic(reading: &Reading) -> bool {
    reading.function.tonicized.is_none() && reading.chord.root == reading.function.key.tonic
}

/// Reports whether a reading's chord is one that the key before the area held lacks.
fn is_own_chord(reading: &Reading, held: &KeyHeld) -> bool {
    held.before.is_some_and(|before| !is_diatonic(reading.chord, before))
}

fn area_evidence(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    assess_area_evidence(context, params, &mut Silent)
}

/// Scores a new segment by the change in the evidence missing for the key area it is heard in:
/// a share of the cost of what is missing while the area is held, and the whole of it when the area is left.
/// Records the area entered or left, the evidence that a segment heard in the area adds,
/// the time it adds where it adds nothing else, and what the piece's first area lacks as it opens.
pub fn assess_area_evidence<R: Recorder>(
    context: &KeyTransitionContext,
    params: &[f64],
    recorder: &mut R,
) -> f32 {
    let established = ESTABLISHED.read(params);
    let (strong_beat, share) = (STRONG_BEAT.read(params) as u8, PROVISIONAL_SHARE.read(params) as f32);
    let (slices, next) = (context.history.slices, context.next);
    let Some(previous) = context.previous else {
        let opening = Evidence::opening(next);
        let score = -share * opening.missing(established);
        if R::ON && score != 0.0 {
            let finding = Finding::new("home_key_opened", score).value("key", next.function.key.name());
            recorder.record(opening.conditions(finding, established));
        }
        return score;
    };
    let Some(opened) = slices.get(previous.heard.start as usize) else { return 0.0 };
    let before = context.history.remembered_before();
    let was = Evidence::of(&before, Some(&previous.reading()), slices, opened, strong_beat);
    let counted = share * was.missing(established);
    let memory = context.remembered();
    if context.departure().is_some() {
        let left = Evidence::of(&memory, None, slices, context.slice, strong_beat);
        let start = slices.partition_point(|s| s.start < context.slice.start - 1e-6) as u32;
        let entered = memory.entering(next.function.key, start);
        let opening = Evidence::of(&entered, Some(next), slices, context.slice, strong_beat);
        let left_score = counted - left.missing(established);
        let entered_score = -share * opening.missing(established);
        if R::ON && left_score != 0.0 {
            let finding = Finding::new("area_left", left_score)
                .value("left", memory.held.key.name())
                .value("area_slice", memory.held.start);
            recorder.record(left.conditions(finding, established));
        }
        if R::ON && entered_score != 0.0 {
            let finding = Finding::new("area_entered", entered_score)
                .value("from", memory.held.key.name())
                .value("to", next.function.key.name())
                .value("root", tpc_name(next.chord.root))
                .value("quality", next.chord.quality.label());
            recorder.record(opening.conditions(finding, established));
        }
        return left_score + entered_score;
    }
    let now = Evidence::of(&memory, Some(next), slices, context.slice, strong_beat);
    let score = counted - share * now.missing(established);
    let newly = |was: bool, now: bool| now && !was;
    let (tonic, cadence, own_chord) =
        (newly(was.tonic, now.tonic), newly(was.cadence, now.cadence), newly(was.own_chord, now.own_chord));
    if R::ON && score != 0.0 && (tonic || cadence || own_chord) {
        let outside: Vec<String> = memory.held.before.map_or(Vec::new(), |before| {
            next.chord.members().filter(|&member| !before.is_scale_tone(member)).map(tpc_name).collect()
        });
        let finding = Finding::new("evidence_heard", score)
            .value("key", memory.held.key.name())
            .value("from", memory.held.before.map(|before| before.name()))
            .value("root", tpc_name(next.chord.root))
            .value("quality", next.chord.quality.label())
            .value("outside_key", outside)
            .value("area_slice", memory.held.start)
            .condition_if(tonic, "new_tonic", Bears::For)
            .condition_if(cadence, "new_cadence", Bears::For)
            .condition_if(own_chord, "new_own_chord", Bears::For);
        recorder.record(finding);
    } else if R::ON && score != 0.0 {
        let finding = Finding::new("time_heard", score)
            .value("key", memory.held.key.name())
            .value("time", now.time)
            .value("area_slice", memory.held.start);
        recorder.record(finding);
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::bass::Bass;
    use crate::engine::model::{ChordSegment, Function, KeySegment};
    use crate::engine::test_layers::{history_after, key_segment, path_heard};
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn tpc(name: &str) -> i32 {
        tpc_from_name(name).unwrap()
    }

    /// A major triad on `root`, read diatonically in `key` major.
    fn reading(key: &str, root: &str) -> Reading {
        let key = Key::new(tpc(key), Mode::Major);
        Reading { chord: Chord::new(tpc(root), Quality::Major), function: Function::diatonic(key) }
    }

    /// A segment of a root-position major triad, given as (key, root).
    fn segment(&(key, root): &(&str, &str)) -> KeySegment {
        let segment = key_segment(reading(key, root));
        let bass = Bass { note: Some((40, tpc(root))), ..Bass::default() };
        KeySegment { heard: ChordSegment { bass, ..segment.heard }, ..segment }
    }

    /// One-quarter-note slices on strong beats, in one phrase.
    fn slices(count: usize) -> Vec<Slice> {
        let slice = |i: usize| Slice {
            start: i as f64,
            duration: 1.0,
            notes: vec![],
            measure: 0,
            metric_level: 4,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        };
        (0..count).map(slice).collect()
    }

    /// Scores and records moving, after a path of chords given as (key, root), to the next chord,
    /// with the default parameters.
    fn transition(chords: &[(&str, &str)], next: (&str, &str)) -> (f32, Vec<Finding>) {
        let slices = slices(chords.len() + 1);
        let path = path_heard(&chords.iter().map(segment).collect::<Vec<_>>(), &slices);
        let history = history_after(&path, &slices);
        let (previous, next) = (path.segment(history.last), reading(next.0, next.1));
        let context = KeyTransitionContext::new(Some(&previous), &next, &slices[chords.len()], history);
        let params = RULES[0].default_params();
        let mut findings = Vec::new();
        let score = assess_area_evidence(&context, &params, &mut findings);
        assert_eq!(score, area_evidence(&context, &params));
        (score, findings)
    }

    /// The share counted for one kind of evidence missing while an area is held.
    const KIND: f32 = PROVISIONAL_SHARE.default as f32 / 4.0;

    /// The share counted for one quarter note of the time an area needs, while it is held.
    const QUARTER_NOTE: f32 = KIND / 16.0;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn leaving_the_first_area_needs_no_cadence_and_entering_a_key_counts_what_it_lacks() {
        let (score, findings) = transition(&[("C", "C")], ("G", "G"));
        let left = findings.iter().find(|f| f.kind == "area_left").unwrap();
        assert!(left.has("cadence") && left.has("own_chord") && left.has("tonic"));
        let entered = findings.iter().find(|f| f.kind == "area_entered").unwrap();
        assert!(entered.has("tonic") && entered.has("no_cadence") && entered.has("no_own_chord"));
        let left_score = KIND - (0.25 - 1.0 / 64.0);
        assert!(close(score, left_score - 3.0 * KIND), "{score}");
    }

    #[test]
    fn a_chord_the_key_before_lacks_repays_its_share() {
        let (score, findings) = transition(&[("C", "C"), ("G", "G")], ("G", "D"));
        assert!(close(score, KIND + QUARTER_NOTE), "{score}");
        assert_eq!(findings[0].values["outside_key"], serde_json::json!(["F#"]));
        assert!(findings[0].has("new_own_chord"));
    }

    #[test]
    fn the_tonic_chord_repays_its_share() {
        let (score, findings) = transition(&[("C", "C"), ("G", "D")], ("G", "G"));
        assert!(close(score, KIND + QUARTER_NOTE), "{score}");
        assert!(findings[0].has("new_tonic"));
    }

    #[test]
    fn an_authentic_cadence_repays_its_share_once_its_tonic_has_closed() {
        let (score, findings) = transition(&[("C", "C"), ("G", "D"), ("G", "G")], ("G", "C"));
        assert!(close(score, KIND + QUARTER_NOTE), "{score}");
        assert!(findings[0].has("new_cadence"));
    }

    #[test]
    fn time_in_the_area_alone_repays_its_share() {
        let (score, findings) = transition(&[("C", "C"), ("G", "D"), ("G", "G")], ("G", "G"));
        assert!(close(score, KIND + QUARTER_NOTE), "the cadence closes here: {score}");
        let (score, findings_later) =
            transition(&[("C", "C"), ("G", "D"), ("G", "G"), ("G", "C")], ("G", "C"));
        assert!(close(score, QUARTER_NOTE), "{score}");
        assert_eq!(findings[0].kind, "evidence_heard");
        assert_eq!(findings_later[0].kind, "time_heard");
    }

    #[test]
    fn leaving_an_area_charges_in_full_what_is_still_missing() {
        let (score, findings) = transition(&[("C", "C"), ("G", "G"), ("G", "D")], ("C", "F"));
        let left = findings.iter().find(|f| f.kind == "area_left").unwrap();
        assert!(left.has("no_cadence") && left.has("tonic") && left.has("own_chord"));
        let counted = 4.0 * KIND * (0.5 - 1.0 / 64.0);
        let missing = 0.5 - 2.0 / 64.0;
        assert!(close(left.raw, counted - missing), "{}", left.raw);
        let entered = findings.iter().find(|f| f.kind == "area_entered").unwrap();
        assert!(close(score, left.raw + entered.raw), "{score}");
    }
}
