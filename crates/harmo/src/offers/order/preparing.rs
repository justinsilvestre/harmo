//! A chord that prepares an applied dominant, named by way of the degree that the dominant is applied to (docs/design/listener-state.md,
//! "A chord that prepares an applied dominant"). In G major an F major chord before V65/IV is IV/IV, and in D major a
//! half-diminished seventh on F♯ before V7/ii is ii of that degree and not a leading-tone chord of IV (Kostka, Payne and Almén
//! 2023, p. 289). Such chords "relate to the goal chord", and "may be labeled in
//! relation to the tonicized key" (Burstein and Straus 2016, p. 386). A diatonic chord keeps its own numeral.

use super::applied_to::AppliedTo;
use super::by_resolution::{chord_after, over_same_bass};
use super::look_back::Ranked;
use crate::rules::function::vocabulary::{interpret, reads_as_diatonic};
use crate::rules::key::sign::is_dominant_of;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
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
            for over in ranked.over_each_bass(heard) {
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
/// there, or an augmented sixth chord, and isn't one of the key's own scale.
fn prepared(chord: Chord, dominant: &Label) -> Option<Key> {
    let degree = dominant.tonicized.filter(|degree| is_dominant_of(dominant.chord(), *degree))?;
    let is_read = interpret(degree, chord).iter().any(|function| function.tonicized.is_none());
    let from_tonic = chord.root - degree.tonic;
    let is_before_dominant = matches!(from_tonic, -1 | 2 | 6);
    (is_read && is_before_dominant && !reads_as_diatonic(dominant.key, chord)).then_some(degree)
}
