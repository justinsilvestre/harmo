//! A chord whose sound has several names, named by where it goes (docs/design/listener-state.md, "A chord named by its resolution"). In a
//! diminished seventh "any tone can serve as the leading tone", and a dominant seventh "can serve either as a V7 or as a Ger+6" (Kostka,
//! Payne and Almén 2023, p. 405). "The actual spelling of the chord is not important" (p. 406), and "the listener can hear this
//! reinterpretation when these chords resolve" (p. 404). So where the chord as it is written doesn't lead on to what follows, but under
//! another name does, the listener names it so too. Only the name is new: what follows is heard as before.

use super::applied_to::{AppliedTo, goal_of};
use super::look_back::Ranked;
use super::six_fours::is_cadential_on;
use crate::engine::model::Function;
use crate::offers::beat::{BEAT_LEVEL, unit};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::function::vocabulary::interpret;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;

/// The names that the chords heard at the slice `now` are given by the chord that follows, each with the reading it renames; `rank` ranks
/// the readings at a slice, if any are offered there.
pub fn names<'a>(
    slices: &[Slice],
    now: usize,
    rank: &impl Fn(usize) -> Option<&'a Ranked>,
) -> Vec<(Label, Label, AppliedTo)> {
    let mut found: Vec<(Label, Label, AppliedTo)> = Vec::new();
    let Some(ranked) = rank(now) else { return found };
    let mut judged: Vec<Chord> = Vec::new();
    for heard in ranked.as_heard() {
        let chord = heard.chord();
        let is_open = matches!(chord.quality, Quality::DiminishedSeventh | Quality::DominantSeventh);
        if !is_open || judged.contains(&chord) || !sounds_whole(slices, now, chord) {
            continue;
        }
        judged.push(chord);
        let Some(at) = chord_after((slices, now), chord, rank) else { continue };
        if leads_as_written((slices, at), chord, rank) {
            continue;
        }
        for (at, next) in over_same_bass((slices, at), rank) {
            for goal in next.first_labels() {
                let Some((function, meant)) = meant_before(chord, goal, (slices, at)) else { continue };
                for over in ranked.over_each_bass(heard) {
                    let bass = pitch_class(over.bass());
                    let Some(bass) = meant.members().find(|&member| pitch_class(member) == bass) else {
                        continue;
                    };
                    let name = Label::new(goal.key, function.tonicized, meant, bass);
                    if !found.iter().any(|(other, _, _)| *other == name) {
                        found.push((name, *over, AppliedTo { goal: *goal, at }));
                    }
                }
            }
        }
    }
    found
}

/// The slices from `at` on over the bass that sounds there, until another is struck on a beat, with the readings at each. Where a suspension, an appoggiatura or a
/// six-four delays a chord, its bass has come already.
pub(super) fn over_same_bass<'a>(
    (slices, at): (&[Slice], usize),
    rank: &impl Fn(usize) -> Option<&'a Ranked>,
) -> impl Iterator<Item = (usize, &'a Ranked)> {
    let bass_at = |i: usize| slices[i].bass().map(|note| note.midi);
    let stays = move |i: usize| bass_at(i) == bass_at(at);
    let lasts = (at..slices.len()).take_while(move |&i| stays(i) || slices[i].metric_level < BEAT_LEVEL);
    lasts.filter(move |&i| stays(i)).filter_map(move |i| Some((i, rank(i)?)))
}

/// Whether every note of the chord sounds in the beat of the slice `now`.
fn sounds_whole(slices: &[Slice], now: usize, chord: Chord) -> bool {
    let (onset, end) = unit(slices, now, BEAT_LEVEL).window();
    let beat = &slices[onset..end.max(now + 1)];
    let sounds = |member: Tpc| {
        beat.iter().flat_map(|slice| &slice.notes).any(|note| pitch_class(note.tpc) == pitch_class(member))
    };
    chord.members().all(sounds)
}

/// The slice after `now` in its phrase at which a chord is heard that has a note outside `chord`. A seventh that moves on before the rest
/// leaves the triad under it.
pub(super) fn chord_after<'a>(
    (slices, now): (&[Slice], usize),
    chord: Chord,
    rank: &impl Fn(usize) -> Option<&'a Ranked>,
) -> Option<usize> {
    let later = (now + 1..slices.len()).take_while(|&at| slices[at].phrase == slices[now].phrase);
    let mut ranked = later.filter(|&at| !slices[at].notes.is_empty()).map_while(|at| Some((at, rank(at)?)));
    let is_part =
        |other: &Label| other.chord().members().all(|member| chord.member_index_enharmonic(member).is_some());
    ranked.find(|(_, ranked)| !ranked.as_heard().any(is_part)).map(|(at, _)| at)
}

/// Whether the chord leads, as it is written, to one heard over the bass of slice `at` until that moves on.
fn leads_as_written<'a>(
    (slices, at): (&[Slice], usize),
    chord: Chord,
    rank: &impl Fn(usize) -> Option<&'a Ranked>,
) -> bool {
    let Some(goal) = goal_of(chord).map(pitch_class) else { return false };
    let is_goal = |label: &Label| {
        let is_six_four = label.inversion == 2 && matches!(label.quality, Quality::Major | Quality::Minor);
        pitch_class(label.root) == goal || is_six_four && pitch_class(label.bass()) == goal
    };
    over_same_bass((slices, at), rank).any(|(_, ranked)| ranked.as_heard().any(is_goal))
}

/// The chord that sounds as `chord` does and goes to `goal`, heard at slice `at`, with its function there: the leading-tone seventh of the
/// goal's root, or the German sixth where the goal is the dominant. A cadential six-four goes with the dominant that it delays.
fn meant_before(chord: Chord, goal: &Label, (slices, at): (&[Slice], usize)) -> Option<(Function, Chord)> {
    let is_six_four = goal.inversion == 2
        && goal.tonicized.is_none()
        && goal.root == goal.key.tonic
        && is_cadential_on(goal.root, slices, at);
    if !matches!(goal.quality, Quality::Major | Quality::Minor | Quality::DominantSeventh) {
        return None;
    }
    let root = if is_six_four { goal.bass() } else { goal.root };
    let is_alike = |meant: Chord| {
        meant != chord && meant.members().all(|note| chord.member_index_enharmonic(note).is_some())
    };
    let functions = |meant: Chord| interpret(goal.key, meant).into_iter();
    if chord.quality == Quality::DiminishedSeventh {
        let meant = Chord::new(root + 5, Quality::DiminishedSeventh);
        let leads = |function: &Function| function.tonicized.unwrap_or(goal.key).tonic == root;
        return is_alike(meant)
            .then(|| functions(meant).find(leads))
            .flatten()
            .map(|function| (function, meant));
    }
    let is_dominant = is_six_four
        || goal.tonicized.is_none()
            && root == goal.key.tonic + 1
            && matches!(goal.quality, Quality::Major | Quality::DominantSeventh);
    let meant = Chord::new(goal.key.tonic + 6, Quality::GermanSixth);
    let own = |function: &Function| function.tonicized.is_none();
    (is_dominant && is_alike(meant))
        .then(|| functions(meant).find(own))
        .flatten()
        .map(|function| (function, meant))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::{C, beats, reading};
    use crate::offers::order::look_back::testing::first_of;
    use crate::theory::key::Mode;

    const F: (&str, Mode) = ("F", Mode::Major);
    const D_MINOR: (&str, Mode) = ("D", Mode::Minor);
    const A_MINOR: (&str, Mode) = ("A", Mode::Minor);

    /// The names that the first of the chords is given, each chord given with its notes, lowest first, and its reading.
    fn names_of_first(chords: &[(&[&str], Label)]) -> Vec<String> {
        let notes: Vec<&[&str]> = chords.iter().map(|(notes, _)| *notes).collect();
        let slices = beats(&notes);
        let ranked: Vec<Ranked> = chords.iter().map(|(_, label)| first_of(&[*label])).collect();
        let named = names(&slices, 0, &|at| ranked.get(at)).into_iter();
        named.map(|(name, _, _)| format!("{} in {}", name.figure(), name.key.name())).collect()
    }

    const DIMINISHED: &[&str] = &["G#", "B", "D", "F"];

    fn diminished() -> Label {
        reading(D_MINOR, Some(A_MINOR), ("G#", Quality::DiminishedSeventh))
    }

    #[test]
    fn a_diminished_seventh_is_named_by_the_chord_a_semitone_above_one_of_its_notes() {
        let c = (["C", "E", "G"].as_slice(), reading(F, None, ("C", Quality::Major)));
        assert_eq!(names_of_first(&[(DIMINISHED, diminished()), c]), ["viio2/V in F"]);
    }

    #[test]
    fn a_diminished_seventh_that_leads_on_as_it_is_written_gets_no_other_name() {
        let a = (["C", "E", "A"].as_slice(), reading(D_MINOR, None, ("A", Quality::Minor)));
        assert_eq!(names_of_first(&[(DIMINISHED, diminished()), a]), Vec::<String>::new());
    }

    #[test]
    fn a_dominant_seventh_that_goes_to_the_dominant_a_semitone_below_is_a_german_sixth() {
        let f7 = (
            ["F", "A", "C", "Eb"].as_slice(),
            reading(("Bb", Mode::Major), None, ("F", Quality::DominantSeventh)),
        );
        let e = (["E", "G#", "B"].as_slice(), reading(A_MINOR, None, ("E", Quality::Major)));
        assert_eq!(names_of_first(&[f7, e]), ["Ger65 in a"]);
        let b_flat =
            (["Bb", "D", "F"].as_slice(), reading(("Bb", Mode::Major), None, ("Bb", Quality::Major)));
        assert_eq!(names_of_first(&[f7, b_flat]), Vec::<String>::new());
    }

    #[test]
    fn a_chord_not_heard_whole_gets_no_other_name() {
        let c = (["C", "E", "G"].as_slice(), reading(C, None, ("C", Quality::Major)));
        assert_eq!(names_of_first(&[(&["B", "D", "F"], diminished()), c]), Vec::<String>::new());
    }
}
