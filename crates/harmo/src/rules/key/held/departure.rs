//! A rule about leaving the key held at a chord that still belongs to it.

use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::{KeyDepartureContext, KeyTransitionContext};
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
    params: &[PROVISIONAL_SHARE],
    hooks: &[Hook::Key(KeyHook::Transition(held_departure)), Hook::Key(KeyHook::Departure(area_left))],
}];

/// The share of the charge counted at the change, before what follows can bear it out.
const PROVISIONAL_SHARE: Param = share_param(
    0,
    1.0,
    "measured: memory revisit (no source says how much counts before the change is borne out; weight 0.25 at share 1 / 0.5 against none: tune alternatives unexplained -0.40 / -0.22, and share 0.5 gains about what weight 0.125 does)",
);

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
    let evidence = Evidence::of(&memory, context.next, context.slice);
    if !evidence.bears_out() {
        return 0.0;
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
}

impl Evidence {
    fn of(memory: &KeyMemory, next: &Reading, slice: &Slice) -> Evidence {
        Evidence {
            own: memory.held.before.is_some_and(|before| !is_diatonic(next.chord, before)),
            cadence: memory.tonic_arrives(next, slice).is_some_and(|level| level >= STRONG_BEAT),
            six_four: memory.open.six_four.is_some() && is_dominant(next, memory),
        }
    }

    /// Reports whether the reading bears out the area held: a chord that the key before lacks,
    /// a tonic arriving in a cadence, or a dominant resolving a cadential six-four.
    fn bears_out(&self) -> bool {
        self.own || self.cadence || self.six_four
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
    }
}

/// Reports whether the area held has been borne out: by a chord of its own or by a cadence.
fn was_borne_out(held: &KeyHeld) -> bool {
    let cadence = held.tonic_arrival.is_some_and(|level| level >= STRONG_BEAT) || held.six_four.is_some();
    held.own_chord_heard || cadence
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

    /// Scores moving, after a path of chords given as (key, root), to the next chord, with half the charge
    /// counted at the change.
    fn transition(chords: &[(&str, &str)], next: (&str, &str)) -> f32 {
        transition_found(chords, next).0
    }

    /// Scores a transition as `transition` does, and returns what was found.
    fn transition_found(chords: &[(&str, &str)], (key, root): (&str, &str)) -> (f32, Vec<Finding>) {
        let path = path_of(&segments(chords));
        let (history, next, slice) = (history_after(&path, &[]), reading(key, root), slice_of(0.0, &[]));
        let previous = path.segment(history.last);
        let context = KeyTransitionContext::new(Some(&previous), &next, &slice, history);
        let mut findings = Vec::new();
        (assess_held_departure(&context, &[0.5], &mut findings), findings)
    }

    /// Scores leaving the key of the last of a path of chords, with half the charge counted at the change.
    fn leaving(chords: &[(&str, &str)]) -> f32 {
        leaving_found(chords).0
    }

    /// Scores leaving as `leaving` does, and returns what was found.
    fn leaving_found(chords: &[(&str, &str)]) -> (f32, Vec<Finding>) {
        let path = path_of(&segments(chords));
        let (history, slice) = (history_after(&path, &[]), slice_of(0.0, &[]));
        let previous = path.segment(history.last);
        let mut findings = Vec::new();
        let context = KeyDepartureContext::new(&previous, &slice, history);
        (assess_area_left(&context, &[0.5], &mut findings), findings)
    }

    #[test]
    fn the_silent_hook_scores_as_the_explainer_does() {
        let path = path_of(&segments(&[("C", "C"), ("G", "G")]));
        let (history, next, slice) = (history_after(&path, &[]), reading("G", "D"), slice_of(0.0, &[]));
        let previous = path.segment(history.last);
        let context = KeyTransitionContext::new(Some(&previous), &next, &slice, history);
        assert_eq!(
            held_departure(&context, &[0.5]),
            assess_held_departure(&context, &[0.5], &mut Vec::new())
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
}
