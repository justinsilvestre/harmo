//! A chord that prepares an applied dominant, named by way of the degree that the dominant is applied to (docs/design/listener-state.md,
//! "A chord that prepares an applied dominant"). In G major an F major chord before V65/IV is IV/IV, and in D major a
//! half-diminished seventh on F♯ before V7/ii is ii of that degree and not a leading-tone chord of IV (Kostka, Payne and Almén
//! 2023, p. 289). Such chords "relate to the goal chord", and "may be labeled in
//! relation to the tonicized key" (Burstein and Straus 2016, p. 386). A chord of the key's own scale keeps its plain numeral, unless it
//! is the six-four that delays the dominant.

use super::applied_to::AppliedTo;
use super::by_resolution::{chord_after, over_same_bass};
use super::look_back::Ranked;
use crate::rules::function::vocabulary::{interpret, reads_as_diatonic};
use crate::rules::key::opening::tonic_triad;
use crate::rules::key::sign::is_dominant_of;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;

/// The names that the chords heard at the slice `now` are given by the applied dominant that follows, each with the reading it
/// renames; `rank` ranks the readings at a slice, if any are offered there.
pub fn names<'a>(
    slices: &[Slice],
    now: usize,
    rank: &impl Fn(usize) -> Option<&'a Ranked>,
) -> Vec<(Label, Label, AppliedTo)> {
    let mut found: Vec<(Label, Label, AppliedTo)> = Vec::new();
    let Some(ranked) = rank(now) else { return found };
    for heard in ranked.as_heard() {
        let chord = heard.chord();
        let Some(at) = chord_after((slices, now), chord, rank) else { continue };
        let after = over_same_bass((slices, at), rank);
        for (at, dominant) in after.flat_map(|(at, next)| next.first_labels().map(move |first| (at, first))) {
            let Some(degree) = prepared(chord, dominant) else { continue };
            let is_six_four = chord.root == degree.tonic;
            // The tonic six-four of the degree delays its dominant over the same bass. As any other chord on that tonic it has a plain numeral.
            let delays =
                |over: &&Label| !is_six_four || over.bass() == dominant.root && dominant.inversion == 0;
            for over in ranked.over_each_bass(heard).filter(delays) {
                let name = Label::new(dominant.key, Some(degree), chord, over.bass());
                if !found.iter().any(|(other, _, _)| *other == name) {
                    found.push((name, *over, AppliedTo { goal: *dominant, at }));
                }
            }
        }
    }
    found
}

/// The degree whose dominant the chord prepares, where the next chord is that dominant: the chord is on the second or fourth degree
/// there, or an augmented sixth chord, and isn't one of the key's own scale; or it is the degree's own triad, whose six-four delays
/// its dominant.
fn prepared(chord: Chord, dominant: &Label) -> Option<Key> {
    let degree = dominant.tonicized.filter(|degree| is_dominant_of(dominant.chord(), *degree))?;
    if chord == tonic_triad(degree) {
        return Some(degree);
    }
    let is_read = interpret(degree, chord).iter().any(|function| function.tonicized.is_none());
    let is_on_a_step_before = match chord.root - degree.tonic {
        -1 | 6 => true,
        // The second degree of a minor key bears a diminished triad. A minor one, as B–D–F♯ before V/vi in C, is no ii of A minor.
        2 => degree.mode == Mode::Major || !matches!(chord.quality, Quality::Minor | Quality::MinorSeventh),
        _ => false,
    };
    (is_read && is_on_a_step_before && !reads_as_diatonic(dominant.key, chord)).then_some(degree)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::{C, beats, reading};
    use crate::offers::order::look_back::testing::first_of;
    use crate::pitch::{Tpc, tpc_from_name};

    const F: (&str, Mode) = ("F", Mode::Major);
    const A_MINOR: (&str, Mode) = ("A", Mode::Minor);

    /// The names that the first of the chords is given, each chord given with its notes, lowest first, and its reading.
    fn names_of_first(chords: &[(&[&str], Label)]) -> Vec<String> {
        let notes: Vec<&[&str]> = chords.iter().map(|(notes, _)| *notes).collect();
        let slices = beats(&notes);
        let ranked: Vec<Ranked> = chords.iter().map(|(_, label)| first_of(&[*label])).collect();
        let named = names(&slices, 0, &|at| ranked.get(at)).into_iter();
        named.map(|(name, _, _)| format!("{} in {}", name.figure(), name.key.name())).collect()
    }

    fn tpc(name: &str) -> Tpc {
        tpc_from_name(name).expect("a note name")
    }

    const B_FLAT: &[&str] = &["Bb", "D", "F"];

    fn b_flat() -> Label {
        reading(F, None, ("Bb", Quality::Major))
    }

    fn applied(root: &str, goal: (&str, Mode)) -> Label {
        reading(C, Some(goal), (root, Quality::DominantSeventh))
    }

    #[test]
    fn a_chord_before_an_applied_dominant_is_named_by_way_of_the_same_degree() {
        let c7 = (["C", "E", "G", "Bb"].as_slice(), applied("C", F));
        assert_eq!(names_of_first(&[(B_FLAT, b_flat()), c7]), ["IV/IV in C"]);
    }

    #[test]
    fn a_chord_of_the_scale_keeps_its_own_numeral() {
        let d_minor = (["D", "F", "A"].as_slice(), reading(C, None, ("D", Quality::Minor)));
        let e7 = (["E", "G#", "B", "D"].as_slice(), applied("E", A_MINOR));
        assert_eq!(names_of_first(&[d_minor, e7]), Vec::<String>::new());
    }

    /// The tonic triad of F over the bass given, before the dominant of F.
    fn tonic_of_f_over(bass: &str, notes: &[&str]) -> Vec<String> {
        let f = Label::new(b_flat().key, None, reading(F, None, ("F", Quality::Major)).chord(), tpc(bass));
        names_of_first(&[(notes, f), (["C", "E", "G", "Bb"].as_slice(), applied("C", F))])
    }

    #[test]
    fn the_six_four_that_delays_an_applied_dominant_is_named_by_way_of_the_same_degree() {
        assert_eq!(tonic_of_f_over("C", &["C", "F", "A"]), ["I64/IV in C"]);
    }

    #[test]
    fn the_triad_of_the_degree_keeps_its_own_numeral_over_another_bass() {
        assert_eq!(tonic_of_f_over("F", &["F", "A", "C"]), Vec::<String>::new());
    }

    #[test]
    fn a_chord_that_the_degree_has_on_another_step_is_not_named_by_way_of_it() {
        let e7 = (["E", "G#", "B", "D"].as_slice(), applied("E", A_MINOR));
        assert_eq!(names_of_first(&[(B_FLAT, b_flat()), e7]), Vec::<String>::new());
    }

    #[test]
    fn a_chord_before_a_dominant_of_the_key_is_named_by_way_of_nothing() {
        let g7 = (["G", "B", "D", "F"].as_slice(), reading(C, None, ("G", Quality::DominantSeventh)));
        assert_eq!(names_of_first(&[(B_FLAT, b_flat()), g7]), Vec::<String>::new());
    }
}
