//! The dominant named from the six-four that delays it (docs/design/listener-state.md, "The cadential six-four").
//!
//! The cadential six-four "does not represent a tonic triad" and "stands for the V that it is delaying" (Kostka, Payne and Almén 2023,
//! pp. 135, 286). So an analyst may write the dominant from the six-four on. Where the six-four is heard first and the next other chord is
//! the dominant in root position, on a beat no stronger than that of the six-four (p. 135), harmo offers that dominant at the six-four too.

use super::look_back::Ranked;
use crate::rules::key::opening::tonic_triad;
use crate::rules::key::sign::is_dominant_of;
use crate::score::slicing::Slice;
use crate::theory::label::Label;
use std::sync::Arc;

/// The dominants in root position that the tonic six-fours heard first at the slice `now` delay, each with the six-four and the slice at
/// which the dominant comes; `rank` ranks the readings at a slice, if any are offered there.
pub fn names(
    slices: &[Slice],
    now: usize,
    rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
) -> Vec<(Label, Label, usize)> {
    let first = |at: usize| -> Vec<Label> {
        let is_phrase = slices[at].phrase == slices[now].phrase;
        let ranked = is_phrase.then(|| rank(at)).flatten();
        ranked.iter().flat_map(|ranked| ranked.first_labels().copied()).collect()
    };
    if slices[now].notes.is_empty() {
        return vec![];
    }
    let is_six_four =
        |label: &Label| label.inversion == 2 && label.chord() == tonic_triad(label.reference_key());
    let delays = |six_four: Label| {
        let is_same_key = |label: &Label| (label.key, label.tonicized) == (six_four.key, six_four.tonicized);
        let goes_on = |at: &usize| {
            let is_tonic = |label: &Label| is_same_key(label) && label.chord() == six_four.chord();
            slices[*at].notes.is_empty() || first(*at).iter().any(is_tonic)
        };
        let comes = (now + 1..slices.len()).find(|at| !goes_on(at))?;
        let is_dominant = |label: &Label| {
            is_same_key(label) && label.inversion == 0 && is_dominant_of(label.chord(), label.reference_key())
        };
        let dominant =
            first(comes).into_iter().find(|label| is_dominant(label) && label.bass() == six_four.bass())?;
        let level = |at: usize| slices[at].metric_level;
        let delaying = (0..now).rev().take_while(goes_on).chain(now..comes);
        (delaying.map(level).max() >= Some(level(comes))).then_some((dominant, six_four, comes))
    };
    first(now).into_iter().filter(is_six_four).filter_map(delays).collect()
}
