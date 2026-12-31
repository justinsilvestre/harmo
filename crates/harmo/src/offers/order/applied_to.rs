//! The key in which a dominant is heard: where a chord goes, as a dominant or leading-tone chord, to a chord that the listener hears
//! first in another key, the listener names it in that key too, whether or not the key was in play when it sounded
//! (docs/design/listener-state.md, "A chord that leads to a chord of another key"). It is applied to the degree that it goes to, or
//! is the key's own dominant, where it goes to the tonic.
//!
//! An applied chord is named in the key of the passage, not in that of the chord that it goes to: with it, "a change of tonic has not
//! taken place" (Kostka, Payne and Almén 2023, p. 256). Which key that is may be heard only as the goal arrives, and "the continuation
//! makes us reinterpret in retrospect" (Aldwell, Schachter and Cadwallader 2019, p. 248).

use super::look_back::Ranked;
use crate::engine::model::Function;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::function::vocabulary::{interpret, interpret_within_degrees};
use crate::rules::key::sign::is_dominant_of;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::Key;
use crate::theory::label::Label;

/// The chord to which a dominant goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppliedTo {
    /// The reading of that chord, in the key in which the dominant is named.
    pub goal: Label,
    /// The slice at which it is heard so.
    pub at: usize,
}

/// The names of the chords heard at the slice `now` in the keys of the chord that they go to as dominants, where that chord is ranked
/// first or is itself named so, each with the reading it renames; `rank` ranks the readings at a slice, if any are offered there.
/// Dominants that follow one another so are all heard on the way to the last (Kostka, Payne and Almén 2023, p. 283).
pub fn names<'a>(
    slices: &[Slice],
    now: usize,
    rank: &impl Fn(usize) -> Option<&'a Ranked>,
) -> Vec<(Label, Label, AppliedTo)> {
    let mut found: Vec<(Label, Label, AppliedTo)> = Vec::new();
    let Some(ranked) = rank(now) else { return found };
    let is_first_in = |key: Key| ranked.first_labels().any(|first| first.key == key);
    for heard in ranked.as_heard() {
        let chord = heard.chord();
        let Some((at, next)) = goal_ahead((slices, now), chord, rank) else { continue };
        let named = names(slices, at, rank);
        let borrowed = next.borrowed_beside_first();
        let goals = next.first_labels().chain(borrowed).chain(named.iter().map(|(name, _, _)| name));
        let mut goals =
            goals.filter(|goal| !is_first_in(goal.key) && function_before(chord, goal).is_some()).peekable();
        // The chords between are judged last, as the dearest to rank.
        if goals.peek().is_none() || !goes_on_to((slices, now), chord, at, rank) {
            continue;
        }
        for goal in goals {
            for over in ranked.of_same_dominant(heard) {
                let Some(function) = function_before(over.chord(), goal) else { continue };
                let name = Label::new(goal.key, function.tonicized, over.chord(), over.bass());
                if !found.iter().any(|(other, _, _)| *other == name) {
                    found.push((name, *over, AppliedTo { goal: *goal, at }));
                }
            }
        }
    }
    found
}

/// The slice after `now` in its phrase at which the chord first gives way to the one that it goes to as a dominant, judged where the root of
/// that one sounds, with the readings there.
fn goal_ahead<'a>(
    (slices, now): (&[Slice], usize),
    chord: Chord,
    rank: &impl Fn(usize) -> Option<&'a Ranked>,
) -> Option<(usize, &'a Ranked)> {
    let root = pitch_class(goal_of(chord)?);
    let later = (now + 1..slices.len()).take_while(|&at| slices[at].phrase == slices[now].phrase);
    let with_root = later.filter(|&at| slices[at].notes.iter().any(|note| pitch_class(note.tpc) == root));
    let mut ranked = with_root.map_while(|at| Some((at, rank(at)?)));
    let (at, next) = ranked.find(|(_, ranked)| !is_heard(chord, ranked))?;
    next.as_heard().any(|goal| goal_of(chord) == Some(goal.root)).then_some((at, next))
}

/// Whether the chord is heard at every slice from `now` up to `end` at which notes sound.
fn goes_on_to<'a>(
    (slices, now): (&[Slice], usize),
    chord: Chord,
    end: usize,
    rank: &impl Fn(usize) -> Option<&'a Ranked>,
) -> bool {
    let mut sounding = (now + 1..end).filter(|&at| !slices[at].notes.is_empty());
    sounding.all(|at| rank(at).is_some_and(|ranked| is_heard(chord, ranked)))
}

/// Whether the chord is as well heard as the one ranked first.
fn is_heard(chord: Chord, ranked: &Ranked) -> bool {
    ranked.as_heard().any(|other| other.chord() == chord)
}

/// The root of the chord to which a chord goes as its dominant or leading-tone chord, if it can be one.
pub(super) fn goal_of(chord: Chord) -> Option<Tpc> {
    match chord.quality {
        Quality::Major | Quality::DominantSeventh => Some(chord.root - 1),
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
            Some(chord.root - 5)
        }
        _ => None,
    }
}

/// The function that the chord has in the goal's key, where it goes to the goal as a dominant: applied to its degree, or the key's own
/// dominant where the goal is the tonic.
fn function_before(chord: Chord, goal: &Label) -> Option<Function> {
    let goes_there = |function: &Function| {
        let goal_key = function.tonicized.unwrap_or(goal.key);
        goal_key.tonic == goal.root && is_dominant_of(chord, goal_key)
    };
    let own = interpret(goal.key, chord);
    let to_borrowed = own
        .iter()
        .all(|function| function.tonicized.is_some())
        .then(|| interpret_within_degrees(goal.key, chord));
    own.into_iter().chain(to_borrowed.into_iter().flatten()).find(goes_there)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::{C, beats, reading};
    use crate::offers::order::look_back::testing::first_of;
    use crate::theory::key::Mode;

    const F: (&str, Mode) = ("F", Mode::Major);
    const C_MINOR: (&str, Mode) = ("C", Mode::Minor);

    /// The names that the first of the chords is given, each chord given with its readings, the first ranked first.
    fn names_of_first(chords: &[Vec<Label>]) -> Vec<String> {
        let slices = beats(&vec![["C", "F", "G", "B", "D", "Bb", "Ab"].as_slice(); chords.len()]);
        let ranked: Vec<Ranked> = chords.iter().map(|labels| first_of(labels)).collect();
        let named = names(&slices, 0, &|at| ranked.get(at)).into_iter();
        named.map(|(name, _, _)| format!("{} in {}", name.figure(), name.key.name())).collect()
    }

    #[test]
    fn a_dominant_seventh_is_applied_to_the_degree_that_it_goes_to() {
        let c7 = reading(F, None, ("C", Quality::DominantSeventh));
        let subdominant = reading(C, None, ("F", Quality::Major));
        assert_eq!(names_of_first(&[vec![c7], vec![subdominant]]), ["V7/IV in C"]);
    }

    #[test]
    fn a_dominant_is_named_in_the_mode_of_the_tonic_that_it_goes_to() {
        let g7 = reading(C, None, ("G", Quality::DominantSeventh));
        let c_minor = reading(C_MINOR, None, ("C", Quality::Minor));
        assert_eq!(names_of_first(&[vec![g7], vec![c_minor]]), ["V7 in c"]);
    }

    #[test]
    fn dominants_that_follow_one_another_are_all_named_in_the_key_that_they_lead_to() {
        let seventh = |key, root| vec![reading(key, None, (root, Quality::DominantSeventh))];
        let first = seventh(("G", Mode::Major), "D");
        let chords = [first, seventh(C, "G"), seventh(F, "C"), vec![reading(F, None, ("F", Quality::Major))]];
        assert_eq!(names_of_first(&chords), ["V7/V in C", "V7/ii in F"]);
    }

    /// The names of a dominant before a chord ranked first in C minor and offered in C major too.
    fn names_before_a_chord_of_c_minor(dominant: &str, goal: (&str, Quality)) -> Vec<String> {
        let dominant = reading(C_MINOR, None, (dominant, Quality::DominantSeventh));
        names_of_first(&[vec![dominant], vec![reading(C_MINOR, None, goal), reading(C, None, goal)]])
    }

    #[test]
    fn a_dominant_is_applied_to_a_borrowed_degree() {
        let names = names_before_a_chord_of_c_minor("Eb", ("Ab", Quality::Major));
        assert!(names.contains(&"V7/bVI in C".into()), "{names:?}");
    }

    #[test]
    fn the_dominant_that_both_modes_share_is_no_borrowed_degree() {
        let names = names_before_a_chord_of_c_minor("D", ("G", Quality::Major));
        assert!(names.iter().all(|name| !name.ends_with(" in C")), "{names:?}");
    }

    #[test]
    fn a_goal_ranked_lower_in_a_key_gives_no_name_in_it() {
        let c7 = reading(F, None, ("C", Quality::DominantSeventh));
        let goal = [reading(F, None, ("F", Quality::Major)), reading(C, None, ("F", Quality::Major))];
        assert_eq!(names_of_first(&[vec![c7], goal.to_vec()]), Vec::<String>::new());
    }

    #[test]
    fn a_chord_that_goes_elsewhere_is_applied_to_nothing() {
        let c7 = reading(F, None, ("C", Quality::DominantSeventh));
        let supertonic = reading(C, None, ("D", Quality::Minor));
        assert_eq!(names_of_first(&[vec![c7], vec![supertonic]]), Vec::<String>::new());
    }
}
