//! Rules about key areas whose tonic chord never sounds.

use crate::engine::key::contexts::{KeyDepartureContext, KeyTransitionContext};
use crate::engine::key::hooks::KeyHook;
use crate::engine::model::KeyHypothesisId;
use crate::engine::provisional::{Provisional, share_param};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::{BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023};

pub const RULES: &[Rule] = &[Rule {
    id: "key.absent_tonic",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer not to leave a key area in which the key's tonic chord never sounded, in any \
              inversion. A key is established by its tonic; an area that holds only other chords \
              of the key, such as a prolonged dominant or leading-tone chord, is better heard as \
              applied chords within the surrounding key, whose goal chord may never arrive. Until \
              the tonic sounds, the area counts as tonicless: a share of the cost is charged as \
              each area opens and repaid when its tonic chord first sounds in it, and leaving the \
              area charges the rest only if it never did.",
    citations: &[
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 152 (the I chord has a Tonic function and establishes tonal repose)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 374 (a tonicization treats a harmony other than I briefly as a tonic; a modulation is long and substantial and confirmed with a cadence)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 286 (secondary dominants may resolve deceptively, so the chord they tonicize need not follow)",
        },
    ],
    principles: &[],
    explainers: &[],
    // Off: no page says an area whose tonic chord never sounds is a tonicization, and a modulating transition
    // "ending on dominant harmony" of the new key (Caplin 2024, p. 588) suggests otherwise
    // (docs/design/listener-state.md).
    default_weight: 0.0,
    params: &[PROVISIONAL_SHARE],
    hooks: &[Hook::Key(KeyHook::Departure(absent_tonic)), Hook::Key(KeyHook::Transition(tonic_arrives))],
}];

/// The share of the cost counted as a key area opens, before its tonic chord can be heard.
const PROVISIONAL_SHARE: Param = share_param(
    0,
    0.15,
    "measured: memory step 5 (no source says when an area without its tonic should cost; 0.1 / 0.15 / 0.25 / 0.5 against 0: tune alternatives unexplained -0.28 / -0.48 / -0.5 / -0.7, and 0.25 and 0.5 add more than 0.01 unexplained chord alternatives per moment in the Well-Tempered Clavier)",
);

/// What an area left without its tonic chord costs.
const TONICLESS: f32 = -1.0;

/// Settles the area left, unless its tonic chord has sounded and settled it already,
/// and counts the provisional share of the area entered.
fn absent_tonic(context: &KeyDepartureContext, params: &[f64]) -> f32 {
    let provisional = Provisional::from_param(&PROVISIONAL_SHARE, params);
    let left = if context.remembered().held.tonic_heard { 0.0 } else { provisional.settled(TONICLESS, 0.0) };
    left + provisional.counted(TONICLESS)
}

/// Settles an area as its tonic chord first sounds in it.
fn tonic_arrives(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    let next = context.next;
    if next.function.tonicized.is_some() || next.chord.root != next.function.key.tonic {
        return 0.0;
    }
    let stays = context.history.last != KeyHypothesisId::NONE && context.departure().is_none();
    if stays && context.remembered().held.tonic_heard {
        return 0.0;
    }
    Provisional::from_param(&PROVISIONAL_SHARE, params).settled(TONICLESS, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::{Function, KeySegment, Reading};
    use crate::engine::test_layers::{history_after, key_segment, path_of};
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::Slice;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    /// Returns a segment of a major triad, read diatonically in a major key.
    fn segment(&(key, root): &(&str, &str)) -> KeySegment {
        let key = Key::new(tpc_from_name(key).unwrap(), Mode::Major);
        let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
        key_segment(Reading { chord, function: Function::diatonic(key) })
    }

    /// Scores leaving the key of the last of a path of segments, each given as (key, chord root),
    /// with nothing of the judgment counted before it settles.
    fn depart(chords: &[(&str, &str)]) -> f32 {
        let path = path_of(&chords.iter().map(segment).collect::<Vec<_>>());
        let (start, duration, notes, measure, metric_level, phrase) = (0.0, 1.0, vec![], 0, 0, 0);
        let slice = Slice {
            start,
            duration,
            notes,
            measure,
            metric_level,
            phrase,
            key_signature: None,
            replaces_ending: None,
        };
        let history = history_after(&path, &[]);
        let previous = path.segment(history.last);
        absent_tonic(&KeyDepartureContext::new(&previous, &slice, history), &[0.0])
    }

    #[test]
    fn leaving_an_area_without_its_tonic_costs() {
        assert_eq!(depart(&[("C", "C"), ("G", "D"), ("G", "D")]), -1.0);
    }

    #[test]
    fn leaving_an_area_that_sounded_its_tonic_is_free() {
        assert_eq!(depart(&[("C", "C"), ("G", "D"), ("G", "G"), ("G", "C")]), 0.0);
    }

    #[test]
    fn a_tonic_chord_before_the_area_does_not_count() {
        assert_eq!(depart(&[("G", "G"), ("C", "C"), ("G", "D")]), -1.0);
    }

    /// Scores opening the next chord, given as (key, chord root), after a path of segments,
    /// with half the judgment counted before it settles.
    fn arrive(chords: &[(&str, &str)], next: (&str, &str)) -> f32 {
        let path = path_of(&chords.iter().map(segment).collect::<Vec<_>>());
        let slice = Slice {
            start: 0.0,
            duration: 1.0,
            notes: vec![],
            measure: 0,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        };
        let (history, next) = (history_after(&path, &[]), segment(&next).reading());
        let previous = path.segment(history.last);
        let context = KeyTransitionContext::new(Some(&previous), &next, &slice, history);
        tonic_arrives(&context, &[0.5])
    }

    #[test]
    fn the_first_tonic_chord_of_an_area_withdraws_the_share_counted() {
        assert_eq!(arrive(&[("C", "C"), ("G", "D")], ("G", "G")), 0.5);
    }

    #[test]
    fn a_later_tonic_chord_of_the_area_settles_nothing() {
        assert_eq!(arrive(&[("G", "G"), ("G", "D")], ("G", "G")), 0.0);
    }
}
