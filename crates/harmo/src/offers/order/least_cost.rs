//! What a reading costs to believe, all told, by which the readings offered are ranked (docs/design/listener-state.md, "The order of
//! the readings offered").
//!
//! The sources that say what speaks for a chord rank none of it above the rest. In Temperley's model each ornamental note "carries
//! a small penalty and these are summed" (2001, p. 161), and so are the scores of all the rules (p. 156). So whatever the comparisons
//! find against a reading is added up. Each finding is something the listener has to accept without support from the notes, and
//! costs as much as a note left unexplained (`cost::NOTE`). `cost` prices the readings to decide which to offer, and takes for each the
//! account that suits it best; here every reading is priced by the same account.

use super::chords::{STEP, steps_in};
use super::cost::NOTE;
use super::spans::Judged;
use super::{Comparison, Moment, Standing, key_index};
use crate::engine::rule::{Citation, Principle};
use crate::pitch::pitch_class;
use crate::rules::sources::{KRUMHANSL_1990, TEMPERLEY_2001, TEMPERLEY_2007};
use crate::theory::label::Label;
use serde::Serialize;

/// The least that has to be believed without support from the notes.
pub const LEAST_COST: Comparison = Comparison {
    id: "order.least_cost",
    summary: "Lists first the reading that asks the listener to accept least without support from the notes. What it asks \
              is added up. Each thing that the other comparisons find against it costs ln 12, as much as naming a note \
              that nothing explains, one of twelve: each note outside its chord on the beat, and one more where its \
              seventh chord is not borne out (order.chord_tones); a note outside it that each time moves on at once by step to a \
              member of it costs only ln 4, since the step names it, one of four, up or down by a semitone or a tone; each of those notes that is strong and doesn't move on \
              by step (order.nonchord_tones); each member that doesn't sound (order.complete); a chord no more stable than \
              a six-four (order.six_four); an essential note left out (order.essential_notes); and another bass than the \
              lowest note at the beat's onset (order.bass). An inversion costs nothing by itself (order.position). Each \
              note left unexplained round the moment costs as much, on average over the part of the beat, the beat, and \
              the half bar, or the bar where it has two or three beats, since nothing says which of these the chord lasts; \
              a member that doesn't count as the chord's own on the beat doesn't count there either. The key costs as much \
              as it makes the music heard less likely than the likeliest key does (order.key_fit), a key put before \
              another no more than that one. The chord costs ln 3 for each step it lies from the tonic of the key that \
              fits the music best, whichever key the reading names it in, since how the chords heard sit in each key has \
              already counted in the fit of the key. The other comparisons decide in turn only between readings that cost \
              the same.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 153–154 (HPR 4: \"Prefer ornamental dissonances that are closely followed by an event a step or half-step \
                      away in pitch height\", though \"there is always a preference for considering events as chord-tones\"); p. 161 (\"since each ornamental dissonance carries a small penalty and these are summed, the penalty for three \
                      ornamental tones in combination can be quite high\"); p. 156 (an analysis is scored \"by evaluating each segment \
                      of the analysis, and summing their scores\"); pp. 150–151 (HPR 2 and the length of chord-spans); pp. 327–328 \
                      (harmonic analysis as \"a search for a parsimonious encoding of musical input\": a chord label chooses the \
                      \"alphabet\" of notes \"most appropriate for encoding the pitches of the segment\")",
        },
        Citation {
            source: TEMPERLEY_2007,
            locator: "pp. 83–90 (the key model, whose log probabilities are added)",
        },
        Citation {
            source: KRUMHANSL_1990,
            locator: "p. 56 (the dominant's root as the third overtone of the tonic)",
        },
    ],
    principles: &[Principle {
        about: "least_cost",
        text: "No single consideration decides how a moment is heard. Each note that a chord doesn't explain, each of its own notes \
               that doesn't sound, and a key that fits the music less well speak against a reading a little, and these add up. The \
               reading with the least against it is listed first.",
        citation: 0,
        pages: "pp. 156, 161",
    }],
    provenance: "measured by the expected order figures against the comparisons deciding in turn (main b40c7cb3) on tune, \
                 975 pieces: an acceptable whole reading first at 79.18% of the music against 78.01%, among the first two \
                 at 86.89% against 85.19%, the chord alone first at 87.22% against 86.04%, the key alone at 91.65% against \
                 91.40%, and 0.318 doubtful readings before the first acceptable one a moment against 0.429; every \
                 expected figure better or unchanged in every set and collection but the key alone among the first three \
                 in the early chorales, 0.17 points lower; the readings offered the same at every moment; in a \
                 blind sample of 149 places, two judges each, the reading put first was wrong in 21% of the verdicts and \
                 the one displaced in 35%",
};

/// What a note outside the chord costs that moves on by step to a member of it: it is named by its step, one of four, up or down
/// by a semitone or a tone.
const STEP_ON: f64 = 4.0;

/// What a reading costs to believe, all told.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct WholeCost {
    /// How many things the other comparisons find against it (`Standing::against`).
    pub against: usize,
    /// How many of these are notes that move on by step to a member of the chord, and so cost less (`Standing::ornamental`).
    pub ornamental: usize,
    /// How many notes its chord leaves unexplained round the moment, on average (`Spans::unexplained_on_average`).
    pub around: f64,
    /// How much less likely its key makes the music heard than the likeliest key, as a difference of natural logarithms.
    pub key: f64,
    /// How many steps its chord lies from the tonic of the key that fits the music heard best, whichever key the reading names it
    /// in: how the chords heard sit in each key already counts in `key`.
    pub steps: u32,
    /// All of it, as a natural logarithm.
    pub total: f64,
}

/// Adds up what a reading costs, given what the other comparisons found.
pub fn least_cost(moment: &Moment, label: &Label, found: &[Standing]) -> Standing {
    let against: usize = found.iter().map(Standing::against).sum();
    let ornamental = found[0].ornamental.len();
    let around = moment.spans.unexplained_on_average(&Judged::as_heard(label, &found[0]));
    let key = moment.keys.shortfall(key_index(pitch_class(label.key.tonic), label.key.mode));
    let steps = steps_in(label.chord(), moment.keys.first());
    let notes = NOTE.ln() * ((against - ornamental) as f64 + around) + STEP_ON.ln() * ornamental as f64;
    let total = notes + key + STEP.ln() * f64::from(steps);
    let cost = WholeCost { against, ornamental, around, key, steps, total: rounded(total) };
    Standing { comparison: LEAST_COST.id, kind: "least_cost", cost: Some(cost), ..Standing::default() }
}

/// Leaves out the last digits, which depend on the order in which the amounts were added.
fn rounded(amount: f64) -> f64 {
    (amount * 1e9).round() / 1e9
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::{C, beats, reading};
    use crate::offers::order::{BeatNotes, KeyFits, compare, deciding, spans::Spans, standings};
    use crate::theory::chord::Quality;

    /// Quarter notes in C major, given the notes of each, as heard at the beat `now`.
    fn moment(chords: &[&[&str]], now: usize) -> Moment {
        let slices = beats(chords);
        let beat = crate::offers::beat::unit(&slices, now, crate::offers::beat::BEAT_LEVEL);
        Moment {
            notes: BeatNotes::in_window(&slices, beat),
            spans: Spans::of(&slices, now),
            keys: KeyFits::of_slices(&slices, now, slices.len() - 1),
            pedals: vec![],
        }
    }

    fn cost_of(moment: &Moment, chord: (&str, Quality)) -> WholeCost {
        standings(moment, &reading(C, None, chord))[0].cost.expect("a cost")
    }

    /// C, E and G last a bar. I in C leaves nothing to accept. V lacks its B and D, leaves C and E outside, both struck again on
    /// each beat without a step onward, and is over another bass.
    #[test]
    fn whatever_the_comparisons_find_is_added_up() {
        let c: &[&str] = &["C", "E", "G"];
        let moment = moment(&[c, c, c, c], 0);
        let one = cost_of(&moment, ("C", Quality::Major));
        assert_eq!((one.against, one.around, one.steps, one.total), (0, 0.0, 0, 0.0));
        let five = cost_of(&moment, ("G", Quality::Major));
        assert_eq!((five.against, five.around, five.steps), (7, 14.0 / 3.0, 1));
        assert!((five.total - ((7.0 + 14.0 / 3.0) * 12f64.ln() + 3f64.ln())).abs() < 1e-6);
    }

    /// A note outside the chord that steps on to a member costs ln 4 in place of ln 12.
    #[test]
    fn a_note_that_steps_on_to_a_member_costs_less() {
        let moment = moment(&[&["C", "E", "G"]], 0);
        let tones = |ornamental: Vec<String>| Standing {
            kind: "chord_tones",
            outside: vec!["A".into()],
            ornamental,
            ..Standing::default()
        };
        let total = |found| {
            least_cost(&moment, &reading(C, None, ("C", Quality::Major)), &[found]).cost.unwrap().total
        };
        assert!((total(tones(vec![])) - 12f64.ln()).abs() < 1e-6);
        assert!((total(tones(vec!["A".into()])) - 4f64.ln()).abs() < 1e-6);
    }

    /// G–B–D lies one step from the tonic in C major, the likeliest key, also where it is named I in G: how it sits in each key
    /// counts in the fit of the key alone.
    #[test]
    fn the_steps_are_counted_in_the_likeliest_key() {
        let (c, g): (&[&str], &[&str]) = (&["C", "E", "G"], &["G", "B", "D"]);
        let moment = moment(&[c, &["F", "A", "C"], g, c], 2);
        let five = reading(C, None, ("G", Quality::Major));
        let one = reading(("G", crate::theory::key::Mode::Major), None, ("G", Quality::Major));
        let [five, one] = [five, one].map(|label| standings(&moment, &label)[0].cost.expect("a cost"));
        assert_eq!((five.steps, one.steps, five.key), (1, 1, 0.0));
        assert!(one.key > 0.0);
    }

    /// A reading that takes in fewer notes on the beat comes first where it costs less in all, and the notes on the beat decide
    /// only between readings that cost the same.
    #[test]
    fn a_note_more_on_the_beat_may_be_outweighed() {
        let held = Standing { kind: "least_cost", ..Standing::default() };
        let with = |total: f64, outside: usize| {
            let cost = WholeCost { against: outside, ornamental: 0, around: 0.0, key: 0.0, steps: 0, total };
            let notes = vec!["A".to_string(); outside];
            let tones = Standing { kind: "chord_tones", outside: notes, ..Standing::default() };
            vec![Standing { comparison: LEAST_COST.id, cost: Some(cost), ..held.clone() }, tones]
        };
        let (cheaper, dearer) = (with(5.0, 1), with(6.0, 0));
        assert!(compare(&cheaper, &dearer).is_lt());
        assert_eq!(deciding(&cheaper, &dearer).map(|found| found.comparison), Some(LEAST_COST.id));
        assert!(compare(&with(5.0, 1), &with(5.0, 0)).is_gt());
    }
}
