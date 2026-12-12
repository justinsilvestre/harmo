//! A rule about leaving the key held at a chord that still belongs to it.

use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::{KeyDepartureContext, KeyHistory, KeyTransitionContext};
use crate::engine::key::hooks::KeyHook;
use crate::engine::model::{KeyHypothesisId, Reading};
use crate::engine::provisional::{Provisional, share_param};
use crate::engine::rule::{Citation, Hook, Param, Principle, Rule, Topic};
use crate::memory::key::{KeyHeld, KeyMemory};
use crate::pitch::tpc_name;
use crate::rules::sources::{CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;

pub const RULES: &[Rule] = &[Rule {
    id: "key.held_departure",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer not to leave the key held at a chord whose notes all belong to it, unless what \
              follows bears the change out: a chord that the old key lacks, or a cadence in the new \
              key. A share of the charge counts at the change and is repaid as soon \
              as the change is borne out; leaving the new area before then charges the rest.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (the consistent use of accidentals that distinguish the second key, and a cadential I64–V in the new key, among the factors that may convince a listener of a modulation)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 304, 312 (the point of modulation is the first chord that functions more convincingly in the second key)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 588 (a modulation's new tonic is confirmed as such by cadential function)",
        },
    ],
    principles: &[
        Principle {
            about: "held_departure",
            text: "A change of key is heard at the first chord that works better in the new key than in the old; a chord that belongs wholly to the old key does not yet show that the key has changed.",
            citation: 1,
            pages: "pp. 304, 312",
        },
        Principle {
            about: "borne_out",
            text: "A modulation is borne out by notes that belong to the new key but not to the old one, or by a cadence in the new key.",
            citation: 0,
            pages: "p. 299",
        },
        Principle {
            about: "left_unborne",
            text: "Without notes foreign to the old key or a cadence in the new one, nothing shows that the music modulated.",
            citation: 0,
            pages: "p. 299",
        },
    ],
    explainers: &[Explainer::KeyTransition(assess_held_departure), Explainer::KeyDeparture(assess_area_left)],
    default_weight: 0.25,
    params: &[PROVISIONAL_SHARE, AT_NEXT_CHORD],
    hooks: &[Hook::Key(KeyHook::Transition(held_departure)), Hook::Key(KeyHook::Departure(area_left))],
}];

/// The share of the charge counted at the change, before what follows can bear it out.
const PROVISIONAL_SHARE: Param = share_param(
    0,
    1.0,
    "measured: memory revisit (no source says how much counts before the change is borne out; weight 0.25 at share 1 / 0.5 against none: tune alternatives unexplained -0.40 / -0.22, and share 0.5 gains about what weight 0.125 does)",
);

/// Whether the change is judged at the chord right after it (1) or at any later chord of the area (0).
const AT_NEXT_CHORD: Param = Param {
    index: 1,
    name: "at_next_chord",
    default: 0.0,
    unit: "switch",
    provenance: "cited: Kostka, Payne and Almen 2023, pp. 304, 312 (find the first chord that functions more naturally in the second key, often one with an accidental not found in the first key or a tonic six-four in the second key, then back up one chord: a diatonic common chord should be there); off until measured",
};

/// The weakest metric level at which a cadence's tonic may arrive, as in `key.cadential_confirmation`.
const STRONG_BEAT: u8 = 3;

/// What leaving the key held at one of its own chords costs, if nothing bears the change out.
const UNMOTIVATED: f32 = -1.0;

fn held_departure(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    assess_held_departure(context, params, &mut Silent)
}

/// Counts the share of a change of key at a chord of the key held, and repays it as soon as what follows
/// bears the new area out. Records the change charged, with the keys on either side, and what bore it out.
pub fn assess_held_departure<R: Recorder>(
    context: &KeyTransitionContext,
    params: &[f64],
    recorder: &mut R,
) -> f32 {
    if context.history.last == KeyHypothesisId::NONE {
        return 0.0;
    }
    let provisional = Provisional::from_param(&PROVISIONAL_SHARE, params);
    let memory = context.remembered();
    if context.departure().is_some() {
        let shared = is_diatonic(context.next.chord, memory.held.key);
        let score = if shared { provisional.counted(UNMOTIVATED) } else { 0.0 };
        if R::ON && score != 0.0 {
            let finding = Finding::new("held_departure", score)
                .value("from", memory.held.key.name())
                .value("to", context.next.function.key.name())
                .value("root", tpc_name(context.next.chord.root))
                .value("quality", context.next.chord.quality.label())
                .condition("chord_of_key_left", Bears::Against);
            recorder.record(finding);
        }
        return score;
    }
    let Some(before) = memory.held.before else { return 0.0 };
    if was_borne_out(&memory.held) {
        return 0.0;
    }
    let at_next_chord = AT_NEXT_CHORD.read(params) != 0.0;
    if at_next_chord && !opened_area(context.history) {
        return 0.0;
    }
    let evidence = Evidence::of(&memory, context.next, context.slice, at_next_chord);
    if !evidence.bears_out() {
        return if at_next_chord { provisional.settled(UNMOTIVATED, 0.0) } else { 0.0 };
    }
    let score = provisional.settled(UNMOTIVATED, 1.0);
    if R::ON && score != 0.0 {
        recorder.record(evidence.finding(score, context.next.chord, (before, &memory.held)));
    }
    score
}

fn area_left(context: &KeyDepartureContext, params: &[f64]) -> f32 {
    assess_area_left(context, params, &mut Silent)
}

/// Charges the rest on leaving an area that nothing bore out, and records the area left.
pub fn assess_area_left<R: Recorder>(context: &KeyDepartureContext, params: &[f64], recorder: &mut R) -> f32 {
    let held = context.remembered().held;
    let Some(before) = held.before else { return 0.0 };
    if was_borne_out(&held) {
        return 0.0;
    }
    if AT_NEXT_CHORD.read(params) != 0.0 && !opened_area(context.history) {
        return 0.0;
    }
    let score = Provisional::from_param(&PROVISIONAL_SHARE, params).settled(UNMOTIVATED, 0.0);
    if R::ON && score != 0.0 {
        let finding = Finding::new("left_unborne", score)
            .value("from", before.name())
            .value("left", held.key.name())
            .value("area_slice", held.start);
        recorder.record(finding);
    }
    score
}

/// What a reading opening in the area held offers to bear the area out.
struct Evidence {
    /// Whether the chord is one that the key before lacks.
    own: bool,
    /// Whether the tonic arrives in a cadence on a strong beat.
    cadence: bool,
    /// Whether the chord is the dominant resolving a cadential six-four.
    six_four: bool,
    /// Whether the chord is the tonic six-four of the key held, counted only where the change is judged at the
    /// chord right after it.
    tonic_six_four: bool,
}

impl Evidence {
    fn of(memory: &KeyMemory, next: &Reading, slice: &Slice, at_next_chord: bool) -> Evidence {
        Evidence {
            own: memory.held.before.is_some_and(|before| !is_diatonic(next.chord, before)),
            cadence: memory.tonic_arrives(next, slice).is_some_and(|level| level >= STRONG_BEAT),
            six_four: memory.open.six_four.is_some() && is_dominant(next, memory),
            tonic_six_four: at_next_chord && is_tonic_six_four(next, memory, slice),
        }
    }

    /// Reports whether the reading bears out the area held: a chord that the key before lacks,
    /// a tonic arriving in a cadence, a dominant resolving a cadential six-four, or, judged at the chord
    /// right after the change, the new key's tonic six-four.
    fn bears_out(&self) -> bool {
        self.own || self.cadence || self.six_four || self.tonic_six_four
    }

    /// Records what bore out the change from `before` to the key held, with the chord's notes outside `before`.
    fn finding(&self, score: f32, chord: Chord, (before, held): (Key, &KeyHeld)) -> Finding {
        let outside: Vec<String> =
            chord.members().filter(|&member| !before.is_scale_tone(member)).map(tpc_name).collect();
        Finding::new("borne_out", score)
            .value("from", before.name())
            .value("to", held.key.name())
            .value("root", tpc_name(chord.root))
            .value("quality", chord.quality.label())
            .value("outside_key", outside)
            .value("area_slice", held.start)
            .condition_if(self.own, "chord_of_its_own", Bears::For)
            .condition_if(self.cadence, "cadence", Bears::For)
            .condition_if(self.six_four, "six_four", Bears::For)
            .condition_if(self.tonic_six_four, "tonic_six_four", Bears::For)
    }
}

/// Reports whether the area held has been borne out: by a chord of its own or by a cadence.
fn was_borne_out(held: &KeyHeld) -> bool {
    let cadence = held.tonic_arrival.is_some_and(|level| level >= STRONG_BEAT) || held.six_four.is_some();
    held.own_chord_heard || cadence
}

/// Reports whether a segment is the first of the area held, the chord at which the key changed.
/// Reports whether the history's latest segment was the first of the area held, the chord at which the key
/// changed: nothing of the area had been heard as it opened.
fn opened_area(history: KeyHistory) -> bool {
    history.remembered_before().held.heard == 0.0
}

/// Returns what the rule reads, once a segment of `chord` opens on slice `opening`, of the key before the area
/// held in `memory` (the memory as the segment opens): whether the change has been borne out, and the key before
/// while the change may still be borne out. Histories that differ only in what this leaves out score alike
/// from then on.
pub fn key_before_read(
    memory: &KeyMemory,
    (opening, chord): (u32, Chord),
    params: &[f64],
) -> (bool, Option<Key>) {
    let held = &memory.held;
    let opens_area = held.start == opening;
    let borne_out =
        was_borne_out(held) || (opens_area && held.before.is_some_and(|before| !is_diatonic(chord, before)));
    if AT_NEXT_CHORD.read(params) != 0.0 {
        return (false, held.before.filter(|_| opens_area && !borne_out));
    }
    (borne_out, held.before.filter(|_| !borne_out))
}

fn is_tonic_six_four(next: &Reading, memory: &KeyMemory, slice: &Slice) -> bool {
    let (chord, function) = (next.chord, next.function);
    let is_tonic =
        function.key == memory.held.key && function.tonicized.is_none() && chord.root == function.key.tonic;
    is_tonic && slice.bass().is_some_and(|note| note.tpc == function.key.tonic + 1)
}

fn is_dominant(next: &Reading, memory: &KeyMemory) -> bool {
    let (chord, function) = (next.chord, next.function);
    function.key == memory.held.key
        && function.tonicized.is_none()
        && chord.root == function.key.tonic + 1
        && matches!(chord.quality, Quality::Major | Quality::DominantSeventh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::{Function, KeySegment};
    use crate::engine::test_layers::{history_after, key_segment, path_of, slice_of};
    use crate::pitch::tpc_from_name;
    use crate::theory::key::Mode;

    /// A major triad on `root`, read diatonically in `key` major.
    fn reading(key: &str, root: &str) -> Reading {
        let key = Key::new(tpc_from_name(key).unwrap(), Mode::Major);
        Reading {
            chord: Chord::new(tpc_from_name(root).unwrap(), Quality::Major),
            function: Function::diatonic(key),
        }
    }

    fn segments(chords: &[(&str, &str)]) -> Vec<KeySegment> {
        chords.iter().map(|&(key, root)| key_segment(reading(key, root))).collect()
    }

    /// Half the charge counted at the change, judged at any later chord of the area.
    const IN_AREA: [f64; 2] = [0.5, 0.0];
    /// Half the charge counted at the change, judged at the chord right after it.
    const AT_NEXT: [f64; 2] = [0.5, 1.0];

    /// Scores moving, after a path of chords given as (key, root), to the next chord.
    fn transition(chords: &[(&str, &str)], next: (&str, &str)) -> f32 {
        transition_with(chords, next, &IN_AREA).0
    }

    /// Scores moving as `transition` does, judging the change at the chord right after it.
    fn transition_at_next(chords: &[(&str, &str)], next: (&str, &str)) -> f32 {
        transition_with(chords, next, &AT_NEXT).0
    }

    /// Scores a transition as `transition` does, and returns what was found.
    fn transition_found(chords: &[(&str, &str)], next: (&str, &str)) -> (f32, Vec<Finding>) {
        transition_with(chords, next, &IN_AREA)
    }

    fn transition_with(
        chords: &[(&str, &str)],
        (key, root): (&str, &str),
        params: &[f64],
    ) -> (f32, Vec<Finding>) {
        let path = path_of(&segments(chords));
        let (history, next, slice) = (history_after(&path, &[]), reading(key, root), slice_of(0.0, &[]));
        let previous = path.segment(history.last);
        let context = KeyTransitionContext::new(Some(&previous), &next, &slice, history);
        let mut findings = Vec::new();
        (assess_held_departure(&context, params, &mut findings), findings)
    }

    /// Scores leaving the key of the last of a path of chords.
    fn leaving(chords: &[(&str, &str)]) -> f32 {
        leaving_with(chords, &IN_AREA).0
    }

    /// Scores leaving as `leaving` does, judging the change at the chord right after it.
    fn leaving_at_next(chords: &[(&str, &str)]) -> f32 {
        leaving_with(chords, &AT_NEXT).0
    }

    /// Scores leaving as `leaving` does, and returns what was found.
    fn leaving_found(chords: &[(&str, &str)]) -> (f32, Vec<Finding>) {
        leaving_with(chords, &IN_AREA)
    }

    fn leaving_with(chords: &[(&str, &str)], params: &[f64]) -> (f32, Vec<Finding>) {
        let path = path_of(&segments(chords));
        let (history, slice) = (history_after(&path, &[]), slice_of(0.0, &[]));
        let previous = path.segment(history.last);
        let mut findings = Vec::new();
        let context = KeyDepartureContext::new(&previous, &slice, history);
        (assess_area_left(&context, params, &mut findings), findings)
    }

    #[test]
    fn the_silent_hook_scores_as_the_explainer_does() {
        let path = path_of(&segments(&[("C", "C"), ("G", "G")]));
        let (history, next, slice) = (history_after(&path, &[]), reading("G", "D"), slice_of(0.0, &[]));
        let previous = path.segment(history.last);
        let context = KeyTransitionContext::new(Some(&previous), &next, &slice, history);
        assert_eq!(
            held_departure(&context, &IN_AREA),
            assess_held_departure(&context, &IN_AREA, &mut Vec::new())
        );
    }

    #[test]
    fn a_charged_change_records_the_keys_on_either_side() {
        let (_, findings) = transition_found(&[("C", "C")], ("G", "G"));
        let values = &findings[0].values;
        assert_eq!((values["from"].as_str(), values["to"].as_str()), (Some("C"), Some("G")));
    }

    #[test]
    fn a_change_at_a_chord_the_old_key_lacks_records_nothing() {
        assert!(transition_found(&[("C", "C")], ("G", "D")).1.is_empty());
    }

    #[test]
    fn a_repaid_change_records_the_notes_foreign_to_the_old_key() {
        let (_, findings) = transition_found(&[("C", "C"), ("G", "G")], ("G", "D"));
        assert_eq!(findings[0].values["outside_key"], serde_json::json!(["F#"]));
    }

    #[test]
    fn a_repaid_change_records_that_a_chord_of_its_own_bore_it_out() {
        let (_, findings) = transition_found(&[("C", "C"), ("G", "G")], ("G", "D"));
        assert!(findings[0].has("chord_of_its_own"));
    }

    #[test]
    fn leaving_an_area_never_borne_out_records_the_area() {
        let (_, findings) = leaving_found(&[("C", "C"), ("G", "G"), ("G", "C")]);
        assert_eq!(findings[0].values["left"].as_str(), Some("G"));
    }

    #[test]
    fn leaving_the_key_at_one_of_its_chords_counts_the_share() {
        assert_eq!(transition(&[("C", "C")], ("G", "G")), -0.5);
    }

    #[test]
    fn leaving_the_key_at_a_chord_it_lacks_costs_nothing() {
        assert_eq!(transition(&[("C", "C")], ("G", "D")), 0.0);
    }

    #[test]
    fn a_chord_the_old_key_lacks_repays_the_share() {
        assert_eq!(transition(&[("C", "C"), ("G", "G")], ("G", "D")), 0.5);
    }

    #[test]
    fn a_later_chord_of_its_own_repays_nothing_more() {
        assert_eq!(transition(&[("C", "C"), ("G", "G"), ("G", "D")], ("G", "D")), 0.0);
    }

    #[test]
    fn leaving_an_area_never_borne_out_charges_the_rest() {
        assert_eq!(leaving(&[("C", "C"), ("G", "G"), ("G", "C")]), -0.5);
    }

    #[test]
    fn leaving_an_area_borne_out_costs_nothing() {
        assert_eq!(leaving(&[("C", "C"), ("G", "G"), ("G", "D")]), 0.0);
    }

    #[test]
    fn at_the_next_chord_a_chord_the_old_key_lacks_repays_the_share() {
        assert_eq!(transition_at_next(&[("C", "C"), ("G", "G")], ("G", "D")), 0.5);
    }

    #[test]
    fn at_the_next_chord_another_common_chord_charges_the_rest() {
        assert_eq!(transition_at_next(&[("C", "C"), ("G", "G")], ("G", "C")), -0.5);
    }

    #[test]
    fn at_the_next_chord_a_later_chord_of_its_own_repays_nothing() {
        assert_eq!(transition_at_next(&[("C", "C"), ("G", "G"), ("G", "C")], ("G", "D")), 0.0);
    }

    #[test]
    fn at_the_next_chord_leaving_after_the_change_charges_the_rest() {
        assert_eq!(leaving_at_next(&[("C", "C"), ("G", "G")]), -0.5);
    }

    #[test]
    fn at_the_next_chord_leaving_a_longer_area_costs_nothing_more() {
        assert_eq!(leaving_at_next(&[("C", "C"), ("G", "G"), ("G", "C")]), 0.0);
    }

    #[test]
    fn at_the_next_chord_the_key_before_is_read_only_as_the_area_opens() {
        let path = path_of(&segments(&[("C", "C"), ("G", "G")]));
        let memory = history_after(&path, &[]).remembered();
        let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
        assert_eq!(key_before_read(&memory, (2, chord), &AT_NEXT), (false, None));
    }
}
