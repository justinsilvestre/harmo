//! The readings of the piece in which each reading offered at a moment is judged, found from what is offered at
//! each moment alone, whatever the order in which it is listed (docs/measures.md, "Keeping a change").
//!
//! The rules that look at a label's neighbours, such as a brief chord left inside the chord around it, a cadential
//! six-four and its resolution, a tonicization, or a change of key placed at another chord, judge a label within a
//! reading of the piece. A reading offered at a moment holds its label for as long as that label is offered around
//! the moment, and goes on, before and after, with any of the readings offered there, each of which goes on in the
//! same way. Every such way of going on is tried and the best verdict counts, as where a piece has two experts.

use crate::equivalence::detail::JudgedReading;
use crate::equivalence::detail::offered::{OfferedReading, runs_of};
use harmo::theory::label::Label;

/// Judges each label offered at each frame within every reading of the piece that it can stand in, and keeps the
/// best verdict, so that the verdict does not depend on the order in which the labels are listed.
///
/// A label's stretch is the run of frames around the frame at which it is offered. On either side of the stretch,
/// the reading goes on with each label offered at the next frame, over that label's own stretch, and so on
/// (`OfferedReading`). `judge(reading, frame, index)` judges `offered[frame][index]` within the readings; it gives
/// the best verdict that any of them gives, since each rule that looks at the neighbours holds where it holds in one
/// of them. A frame that `judge` leaves without a verdict has `None`.
pub fn judge_in_contexts<T: Copy>(
    offered: &[Vec<Label>],
    judge: &dyn Fn(&JudgedReading, usize, usize) -> Option<T>,
) -> Vec<Vec<Option<T>>> {
    let count = offered.len();
    let distinct: Vec<Vec<Label>> = offered.iter().map(|labels| distinct_labels(labels)).collect();
    let mut verdicts: Vec<Vec<Option<T>>> = offered.iter().map(|labels| vec![None; labels.len()]).collect();
    let mut buffer: Vec<Option<Label>> = vec![None; count];
    let runs = runs_of(&distinct);
    for start in 0..count {
        for (&label, &(first, end)) in distinct[start].iter().zip(&runs[start]) {
            if first != start {
                continue;
            }
            buffer[start..end].fill(Some(label));
            let reading =
                JudgedReading::offered(&buffer, OfferedReading::new(label, (start, end), (&distinct, &runs)));
            for frame in start..end {
                for (index, _) in offered[frame].iter().enumerate().filter(|(_, l)| **l == label) {
                    verdicts[frame][index] = judge(&reading, frame, index);
                }
            }
            buffer[start..end].fill(None);
        }
    }
    verdicts
}

/// Returns the labels with each one once.
fn distinct_labels(labels: &[Label]) -> Vec<Label> {
    let mut distinct: Vec<Label> = Vec::with_capacity(labels.len());
    for &label in labels {
        if !distinct.contains(&label) {
            distinct.push(label);
        }
    }
    distinct
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::pitch::tpc_from_name;
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::{Key, Mode};

    fn label(root: &str) -> Label {
        let key = Key::new(tpc_from_name("C").unwrap(), Mode::Major);
        let root = tpc_from_name(root).unwrap();
        Label::new(key, None, Chord::new(root, Quality::Major), root)
    }

    #[test]
    fn a_label_holds_for_as_long_as_it_is_offered() {
        let (c, g) = (label("C"), label("G"));
        let offered = vec![vec![c], vec![c, g], vec![g]];
        let judge = |reading: &JudgedReading, frame: usize, _: usize| Some(reading.span_at(frame));
        assert_eq!(judge_in_contexts(&offered, &judge)[1], vec![Some((0, 2)), Some((1, 3))]);
    }

    #[test]
    fn a_label_reached_only_after_the_moment_is_near_it_only_looking_ahead() {
        let (c, d, g) = (label("C"), label("D"), label("G"));
        let offered = vec![vec![c], vec![d], vec![d, g], vec![g]];
        let runs = runs_of(&offered);
        let reading = OfferedReading::new(c, (0, 1), (&offered, &runs));
        let near = |after: usize| {
            let mut near = reading.labels_near((0, 8, after));
            near.sort_by_key(|label| label.degree.number);
            near
        };
        assert_eq!(near(0), vec![c]);
        // The reading goes on with D over its whole stretch, so G is reached only after it.
        assert_eq!(near(2), vec![c, d]);
        assert_eq!(near(3), vec![c, d, g]);
    }
}
