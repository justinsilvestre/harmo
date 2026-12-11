//! Rules about whether a key area was confirmed before the music leaves it.

use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::{KeyCloseContext, KeyDepartureContext};
use crate::engine::key::hooks::KeyHook;
use crate::engine::provisional::{Provisional, share_param};
use crate::engine::rule::{Citation, Hook, Param, Principle, Rule, Topic};
use crate::memory::key::KeyMemory;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};
use crate::score::slicing::Slice;

pub const RULES: &[Rule] = &[Rule {
    id: "key.unconfirmed_departure",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer not to leave a key area that no cadence has confirmed. A key area is confirmed \
                  by a phrase ending (a fermata), a root-position V–I with the tonic on a strong beat, \
                  or a cadential six-four resolving to V; an area left unconfirmed is better heard as \
                  a tonicization within the surrounding key. A listener's analysis at each moment is \
                  the best analysis of the music heard so far, so an area counts as unconfirmed until \
                  its confirmation is heard: a share of the cost is charged as each area opens and \
                  repaid when a segment closes that confirms it (or at the end of the piece), and \
                  leaving the area charges the rest only if it is still unconfirmed. An area left \
                  unconfirmed therefore costs the full weight and a confirmed one nothing. The \
                  piece's first key area is exempt, since the opening establishes the main key: its \
                  charge as the piece opens is the same for every reading, so it is left out, and \
                  leaving it unconfirmed repays it.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (a cadential I64–V in the new key among the factors that may convince a listener of a modulation)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 315 (short modulations that return at once to the first key are better called tonicizations)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 23 (the role of a cadential progression is to confirm a tonal center)",
        },
        Citation { source: CAPLIN_2024, locator: "p. 85 (a quick modulation confirmed by an IAC)" },
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 205–206, 214 (at each moment the preferred analysis is the best analysis of what has been heard; provisional key sections may later be revised)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 374 (a modulation is, most importantly, confirmed with a cadence; a brief change of key not confirmed with a cadence is regarded as a tonicization)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 588, 591 (a modulation's new tonic is confirmed by cadential function; a tonicized region does not receive cadential confirmation)",
        },
    ],
    principles: &[
        Principle {
            about: "unconfirmed_area",
            text: "A new key is confirmed by a cadence in it; a brief turn to a key that no cadence confirms is better heard as a tonicization within the first key.",
            citation: 5,
            pages: "p. 374",
        },
        Principle {
            about: "area_confirmed",
            text: "A cadence confirms the key it closes in.",
            citation: 2,
            pages: "p. 23",
        },
    ],
    explainers: &[Explainer::KeyDeparture(assess_departure), Explainer::KeyClose(assess_confirmed_area)],
    default_weight: 0.5,
    params: &[STRONG_BEAT, PROVISIONAL_SHARE],
    hooks: &[Hook::Key(KeyHook::Departure(unconfirmed_departure)), Hook::Key(KeyHook::Close(confirmed_area))],
}];

/// The weakest metric level on which a cadential tonic may arrive (3 = mid-measure in duple meters).
pub(crate) const STRONG_BEAT: Param = Param {
    index: 0,
    name: "strong_beat",
    default: 3.0,
    unit: "metric level",
    provenance: "chosen: 1a69a17, round 4 (as in key.cadential_confirmation); measured: sweeps/round7-constants.json, round 7 (2 / 4: tune full +0.01 / -0.05; kept)",
};

/// The share of the cost charged as a key area opens rather than when it is left.
const PROVISIONAL_SHARE: Param = share_param(
    1,
    0.5,
    "measured: 4f824a9, branch key-areas-provisional (no source says when an unconfirmed area should cost; 0 / 0.25 / 0.5 / 0.75 / 1: tune key now +0 / +0.31 / +0.47 / +0.55 / +0.56, full +0 / -0.01 / -0.01 / -0.08 / -0.14)",
);

/// What an area left unconfirmed costs.
const UNCONFIRMED: f32 = -1.0;

fn unconfirmed_departure(context: &KeyDepartureContext, params: &[f64]) -> f32 {
    assess_departure(context, params, &mut Silent)
}

/// Scores leaving a key as `unconfirmed_departure` does, and records whether the key left was confirmed
/// and that the new key area opens unconfirmed. Leaving an area that no cadence has confirmed settles
/// its judgment: the cost stands, except for the piece's first area, which is exempt.
pub fn assess_departure<R: Recorder>(context: &KeyDepartureContext, params: &[f64], recorder: &mut R) -> f32 {
    let provisional = Provisional::from_param(&PROVISIONAL_SHARE, params);
    let (held, strong_beat) = (context.remembered().held, STRONG_BEAT.read(params) as u8);
    let confirmation = held.confirmation(context.history.slices, context.slice, strong_beat);
    let (condition, withdrawn) = match confirmation {
        Some(_) => ("left_key_confirmed", None),
        None if held.opens_piece => ("left_key_opened_piece", Some(1.0)),
        None => ("left_key_unconfirmed", Some(0.0)),
    };
    let left = withdrawn.map_or(0.0, |withdrawn| provisional.settled(UNCONFIRMED, withdrawn));
    let score = left + provisional.counted(UNCONFIRMED);
    if R::ON {
        let finding = Finding::new("unconfirmed_area", score)
            .value("left", held.key.name())
            .value("area_slice", held.start)
            .condition(condition, Bears::Neither);
        recorder.record(finding);
    }
    score
}

fn confirmed_area(context: &KeyCloseContext, params: &[f64]) -> f32 {
    assess_confirmed_area(context, params, &mut Silent)
}

/// Repays the provisional share when the closing segment confirms a key area
/// that was unconfirmed when the segment opened, and records the confirmation.
pub fn assess_confirmed_area<R: Recorder>(
    context: &KeyCloseContext,
    params: &[f64],
    recorder: &mut R,
) -> f32 {
    let strong_beat = STRONG_BEAT.read(params) as u8;
    let Some(opening) = context.slices.first() else { return 0.0 };
    let before = context.history.remembered_before();
    if !is_confirming(context, &before, opening, strong_beat) {
        return 0.0;
    }
    let was_confirmed = before.held.confirmation(context.history.slices, opening, strong_beat).is_some();
    if was_confirmed {
        return 0.0;
    }
    let score = Provisional::from_param(&PROVISIONAL_SHARE, params).settled(UNCONFIRMED, 1.0);
    if R::ON && score != 0.0 {
        let finding = Finding::new("area_confirmed", score)
            .value("key", before.held.key.name())
            .value("area_slice", before.held.start);
        recorder.record(finding);
    }
    score
}

/// Reports whether the closing segment, which opened on `opening` with the memory `before`,
/// ends at a phrase ending or at the end of the piece, or completes a cadence that confirms its key.
fn is_confirming(context: &KeyCloseContext, before: &KeyMemory, opening: &Slice, strong_beat: u8) -> bool {
    let ends_phrase = context.next_slice.is_none_or(|next| next.phrase != opening.phrase);
    let completion = before.open.completed_by(context.segment, context.history.slices);
    ends_phrase || completion.is_some_and(|completion| completion.confirms(strong_beat))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::bass::Bass;
    use crate::engine::model::{ChordSegment, Function};
    use crate::engine::model::{KeySegment, Reading};
    use crate::engine::ruleset::RuleSet;
    use crate::engine::test_layers::{history_after, key_segment, path_heard};
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Chord;
    use crate::theory::chord::Quality;
    use crate::theory::key::{Key, Mode};

    fn tpc(name: &str) -> i32 {
        tpc_from_name(name).unwrap()
    }

    fn reading(key: &str, root: &str, quality: Quality) -> Reading {
        let key = Key::new(tpc(key), Mode::Major);
        Reading { chord: Chord::new(tpc(root), quality), function: Function::diatonic(key) }
    }

    fn slice(metric_level: u8, phrase: usize) -> Slice {
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: vec![],
            measure: 0,
            metric_level,
            phrase,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Returns a one-slice segment given as (key, root, quality, bass).
    fn segment(&(key, root, quality, bass): &(&str, &str, Quality, &str)) -> KeySegment {
        let segment = key_segment(reading(key, root, quality));
        let bass = Bass { note: Some((40, tpc(bass))), ..Bass::default() };
        KeySegment { heard: ChordSegment { bass, ..segment.heard }, ..segment }
    }

    /// Scores leaving the key of the last of a path of segments,
    /// with slices at the given metric levels and phrases (one more slice than the path,
    /// for the new segment).
    fn depart(chords: &[(&str, &str, Quality, &str)], slices: &[Slice]) -> f32 {
        depart_with_share(chords, slices, 0.0)
    }

    /// Scores leaving the key of the last of a path of segments, as `depart` does,
    /// with the given provisional share.
    fn depart_with_share(chords: &[(&str, &str, Quality, &str)], slices: &[Slice], share: f64) -> f32 {
        let path = path_heard(&chords.iter().map(segment).collect::<Vec<_>>(), slices);
        let history = history_after(&path, slices);
        let previous = path.segment(history.last);
        unconfirmed_departure(
            &KeyDepartureContext::new(&previous, &slices[chords.len()], history),
            &[STRONG_BEAT.default, share],
        )
    }

    /// Scores closing the last of a path of segments, which opens on the slice of its index.
    /// The piece ends after it when there is no slice beyond the path.
    fn close(chords: &[(&str, &str, Quality, &str)], slices: &[Slice]) -> f32 {
        let path = path_heard(&chords.iter().map(segment).collect::<Vec<_>>(), slices);
        let history = history_after(&path, slices);
        let (segment, last) = (path.segment(history.last), chords.len() - 1);
        let (span, next_slice) = (&slices[last..chords.len()], slices.get(chords.len()));
        confirmed_area(
            &KeyCloseContext { segment: &segment, slices: span, next_slice, history },
            &RULES[0].default_params(),
        )
    }

    /// Returns what a key area confirmed by an authentic cadence costs, under the given weight:
    /// the share charged as it opens after a confirmed area in C, and the share repaid
    /// when its tonic closes.
    fn confirmed_area_cost(weight: f32) -> f32 {
        let overrides = [("key.unconfirmed_departure".to_string(), weight)].into_iter().collect();
        let rules = RuleSet::new(RULES.to_vec(), &overrides).unwrap();
        let chords =
            [("C", "G", MAJOR, "G"), ("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "G")];
        let (segments, slices) = (chords.iter().map(segment).collect::<Vec<_>>(), strong(5));
        let before = path_heard(&segments[..2], &slices);
        let history = history_after(&before, &slices);
        let previous = before.segment(history.last);
        let context = KeyDepartureContext::new(&previous, &slices[2], history);
        let entry: f32 = rules.key.score_departures(&context).iter().sum();
        let path = path_heard(&segments, &slices);
        let history = history_after(&path, &slices);
        let tonic = path.segment(history.last);
        let context =
            KeyCloseContext { segment: &tonic, slices: &slices[3..4], next_slice: slices.get(4), history };
        entry + rules.key.score_close(&context)
    }

    fn strong(count: usize) -> Vec<Slice> {
        (0..count).map(|_| slice(4, 0)).collect()
    }

    const MAJOR: Quality = Quality::Major;

    #[test]
    fn leaving_an_uncadenced_area_costs() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "B")];
        assert_eq!(depart(&chords, &strong(4)), -1.0);
    }

    #[test]
    fn leaving_an_area_confirmed_by_an_authentic_cadence_is_free() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "G")];
        assert_eq!(depart(&chords, &strong(4)), 0.0);
    }

    #[test]
    fn authentic_cadence_with_the_tonic_on_a_weak_beat_does_not_confirm() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "G")];
        let slices = [slice(4, 0), slice(4, 0), slice(1, 0), slice(4, 0)];
        assert_eq!(depart(&chords, &slices), -1.0);
    }

    #[test]
    fn leaving_an_area_confirmed_by_a_cadential_six_four_is_free() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "G", MAJOR, "D"), ("G", "D", MAJOR, "D")];
        assert_eq!(depart(&chords, &strong(4)), 0.0);
    }

    #[test]
    fn leaving_an_area_after_a_fermata_is_free() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "B")];
        let slices = [slice(4, 0), slice(4, 0), slice(4, 0), slice(4, 1)];
        assert_eq!(depart(&chords, &slices), 0.0);
    }

    #[test]
    fn leaving_the_first_area_of_the_piece_is_free() {
        let chords = [("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "B")];
        assert_eq!(depart(&chords, &strong(3)), 0.0);
    }

    #[test]
    fn leaving_an_unconfirmed_area_costs_the_whole_weight_whatever_the_share() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "B")];
        assert_eq!(depart_with_share(&chords, &strong(4), 0.5), -1.0);
    }

    #[test]
    fn leaving_a_confirmed_area_charges_the_share_for_the_area_entered() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "G")];
        assert_eq!(depart_with_share(&chords, &strong(4), 0.5), -0.5);
    }

    #[test]
    fn leaving_the_unconfirmed_first_area_repays_its_share() {
        let chords = [("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "B")];
        assert_eq!(depart_with_share(&chords, &strong(3), 0.5), 0.0);
    }

    #[test]
    fn closing_the_tonic_of_an_authentic_cadence_repays_the_share() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D"), ("G", "G", MAJOR, "G")];
        assert_eq!(close(&chords, &strong(4)), PROVISIONAL_SHARE.default as f32);
    }

    #[test]
    fn a_second_cadence_does_not_confirm_the_area_again() {
        let chords = [
            ("C", "C", MAJOR, "C"),
            ("G", "D", MAJOR, "D"),
            ("G", "G", MAJOR, "G"),
            ("G", "D", MAJOR, "D"),
            ("G", "G", MAJOR, "G"),
        ];
        assert_eq!(close(&chords, &strong(6)), 0.0);
    }

    #[test]
    fn closing_a_segment_that_ends_a_phrase_repays_the_share() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D")];
        let slices = [slice(4, 0), slice(4, 0), slice(4, 1)];
        assert_eq!(close(&chords, &slices), PROVISIONAL_SHARE.default as f32);
    }

    #[test]
    fn closing_a_segment_that_confirms_nothing_scores_nothing() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D")];
        assert_eq!(close(&chords, &strong(3)), 0.0);
    }

    #[test]
    fn the_end_of_the_piece_repays_the_share() {
        let chords = [("C", "C", MAJOR, "C"), ("G", "D", MAJOR, "D")];
        assert_eq!(close(&chords, &strong(2)), PROVISIONAL_SHARE.default as f32);
    }

    #[test]
    fn retuning_the_weight_leaves_a_confirmed_area_free() {
        assert_eq!(confirmed_area_cost(2.0), 0.0);
    }
}
