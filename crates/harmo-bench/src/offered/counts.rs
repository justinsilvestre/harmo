//! Counts of the readings offered at each moment by practical verdict: the best of them, the alternatives
//! beside the first, each judged whole and by its key and chord alone, and the order in which they are listed.

use crate::practical::Category;
use crate::practical::counts::CategoryCounts;
use crate::practical::tally::{OfferedVerdict, PieceExperts};
use serde::{Deserialize, Serialize};

/// The verdicts on one way of judging the readings offered: on the whole label, its key alone and its chord alone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerCounts {
    pub whole: CategoryCounts,
    pub key: CategoryCounts,
    pub chord: CategoryCounts,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OfferedCounts {
    /// Frames that the main expert labels.
    pub frames: u64,
    /// The readings offered, summed over the frames.
    pub readings: u64,
    /// At each frame, the best category among the readings offered there, taken in each layer on its own.
    /// A frame where nothing is offered counts as unexplained.
    pub best: LayerCounts,
    /// The readings offered after the first, each counted at each frame by its own category.
    pub alternatives: LayerCounts,
    /// Every reading offered, whatever its rank, each counted at each frame by its own category.
    /// Older runs lack it.
    #[serde(default)]
    pub every: LayerCounts,
    /// Frames where an unexplained reading is listed ahead of one that is not.
    pub misordered: u64,
    /// The order at each frame counted, so that it can be compared with another run's moment by moment: runs of
    /// frames alike, each written as its length and the letter of `MomentOrder`, such as `12a3u`. Kept for a piece
    /// only: merged counts leave it empty. Older runs lack it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub moments: String,
    /// The frames whose notes state no chord, judged apart (`thin_texture`). Older runs lack them.
    #[serde(default)]
    pub thin: Option<ThinCounts>,
}

/// The best category offered at the frames whose notes state no chord, each layer on its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThinCounts {
    pub frames: u64,
    pub best: LayerCounts,
}

/// What the readings offered at a moment hold, for judging their order against another run's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MomentOrder {
    /// No reading offered is right, written differently or defensible.
    NoneAcceptable,
    /// An acceptable reading is offered, and no unexplained reading is listed ahead of one.
    InOrder,
    /// An unexplained reading is listed ahead of an acceptable one.
    Misordered,
}

impl MomentOrder {
    fn letter(self) -> char {
        match self {
            MomentOrder::NoneAcceptable => '.',
            MomentOrder::InOrder => 'a',
            MomentOrder::Misordered => 'u',
        }
    }

    fn of_letter(letter: char) -> Option<MomentOrder> {
        match letter {
            '.' => Some(MomentOrder::NoneAcceptable),
            'a' => Some(MomentOrder::InOrder),
            'u' => Some(MomentOrder::Misordered),
            _ => None,
        }
    }

    fn of(verdicts: &[OfferedVerdict]) -> MomentOrder {
        if is_misordered(verdicts) {
            MomentOrder::Misordered
        } else if verdicts.iter().any(|v| v.kind.category().is_acceptable()) {
            MomentOrder::InOrder
        } else {
            MomentOrder::NoneAcceptable
        }
    }

    fn is_acceptable(self) -> bool {
        self != MomentOrder::NoneAcceptable
    }
}

/// The frames where one run lists an unexplained reading ahead of an acceptable one while the other run offers
/// an acceptable reading there: (in `after` where `before` offers one, in `before` where `after` offers one).
/// Returns `None` when either run lacks the order at each frame or they count different frames.
pub fn misordered_where_other_acceptable(
    after: &OfferedCounts,
    before: &OfferedCounts,
) -> Option<(u64, u64)> {
    let moments =
        |counts: &OfferedCounts| moments(&counts.moments).filter(|m| m.len() as u64 == counts.frames);
    let (after, before) = (moments(after)?, moments(before)?);
    if after.len() != before.len() {
        return None;
    }
    let count = |worse: &[MomentOrder], other: &[MomentOrder]| {
        worse.iter().zip(other).filter(|(w, o)| **w == MomentOrder::Misordered && o.is_acceptable()).count()
            as u64
    };
    Some((count(&after, &before), count(&before, &after)))
}

impl OfferedCounts {
    /// Returns every reading offered, whatever its rank, or `None` for a run saved before they were counted.
    pub fn every_offered(&self) -> Option<&LayerCounts> {
        let counted: u64 = self.every.whole.iter().sum();
        (counted > 0 || self.readings == 0).then_some(&self.every)
    }

    /// Adds a frame's offered readings by their verdicts, the first reading first.
    /// `is_thin` says whether the frame's notes state no chord.
    pub fn add_frame(&mut self, verdicts: &[OfferedVerdict], is_thin: bool) {
        self.frames += 1;
        self.readings += verdicts.len() as u64;
        let layers = |v: &OfferedVerdict| [v.kind.category(), v.key, v.chord];
        let mut best = [Category::Unexplained; 3];
        for verdict in verdicts {
            best.iter_mut().zip(layers(verdict)).for_each(|(best, category)| *best = (*best).min(category));
        }
        self.best.add(best);
        let thin = self.thin.get_or_insert_with(ThinCounts::default);
        if is_thin {
            thin.frames += 1;
            thin.best.add(best);
        }
        verdicts.iter().skip(1).for_each(|verdict| self.alternatives.add(layers(verdict)));
        verdicts.iter().for_each(|verdict| self.every.add(layers(verdict)));
        self.misordered += is_misordered(verdicts) as u64;
        push_moment(&mut self.moments, MomentOrder::of(verdicts).letter());
    }

    pub fn merge(&mut self, other: &OfferedCounts) {
        self.frames += other.frames;
        self.readings += other.readings;
        self.best.merge(&other.best);
        self.alternatives.merge(&other.alternatives);
        self.every.merge(&other.every);
        self.misordered += other.misordered;
        if let Some(theirs) = &other.thin {
            let mine = self.thin.get_or_insert_with(ThinCounts::default);
            mine.frames += theirs.frames;
            mine.best.merge(&theirs.best);
        }
    }
}

impl LayerCounts {
    fn add(&mut self, [whole, key, chord]: [Category; 3]) {
        self.whole[whole as usize] += 1;
        self.key[key as usize] += 1;
        self.chord[chord as usize] += 1;
    }

    fn merge(&mut self, other: &LayerCounts) {
        for (mine, theirs) in
            [(&mut self.whole, &other.whole), (&mut self.key, &other.key), (&mut self.chord, &other.chord)]
        {
            mine.iter_mut().zip(theirs).for_each(|(count, extra)| *count += extra);
        }
    }
}

/// Adds a frame to the runs of frames alike, lengthening the last run if the frame is like it.
fn push_moment(runs: &mut String, letter: char) {
    let mut length = 1;
    if runs.ends_with(letter) {
        let digits = &runs[..runs.len() - 1];
        let start = digits.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        length += digits[start..].parse::<u64>().unwrap_or(0);
        runs.truncate(start);
    }
    runs.push_str(&format!("{length}{letter}"));
}

/// Reads the runs of frames alike back into the order at each frame, or `None` if they are malformed.
fn moments(runs: &str) -> Option<Vec<MomentOrder>> {
    let mut moments = vec![];
    let mut length = String::new();
    for c in runs.chars() {
        if c.is_ascii_digit() {
            length.push(c);
        } else {
            let moment = MomentOrder::of_letter(c)?;
            moments.extend(std::iter::repeat_n(moment, length.parse().ok()?));
            length.clear();
        }
    }
    length.is_empty().then_some(moments)
}

/// Reports whether an unexplained reading comes before one that is right, written differently or defensible.
fn is_misordered(verdicts: &[OfferedVerdict]) -> bool {
    let is_unexplained = |v: &OfferedVerdict| !v.kind.category().is_acceptable();
    let first_unexplained = verdicts.iter().position(is_unexplained);
    first_unexplained.is_some_and(|first| verdicts[first..].iter().any(|v| !is_unexplained(v)))
}

/// Counts the verdicts on the readings offered at each frame that the main expert labels.
/// `verdicts` are the verdicts on the readings offered at each frame, as `PieceExperts::offered_verdicts` gives them.
/// `thin` says, for each frame, whether its notes state no chord.
pub fn offered_counts(
    experts: &PieceExperts,
    verdicts: &[Vec<OfferedVerdict>],
    thin: &[bool],
) -> OfferedCounts {
    let mut counts = OfferedCounts { thin: Some(ThinCounts::default()), ..OfferedCounts::default() };
    for (frame, verdicts) in verdicts.iter().enumerate() {
        if experts.is_labelled(frame) {
            counts.add_frame(verdicts, thin.get(frame).copied().unwrap_or(false));
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::practical::Kind;

    fn verdict(kind: Kind, key: Category, chord: Category) -> OfferedVerdict {
        OfferedVerdict { kind, key, chord }
    }

    const UNEXPLAINED: OfferedVerdict =
        OfferedVerdict { kind: Kind::UnexplainedChord, key: Category::Right, chord: Category::Unexplained };
    const DEFENSIBLE: OfferedVerdict =
        OfferedVerdict { kind: Kind::ChordBass, key: Category::Right, chord: Category::Defensible };

    #[test]
    fn each_layer_takes_its_own_best_reading() {
        let mut counts = OfferedCounts::default();
        counts.add_frame(
            &[verdict(Kind::UnexplainedKey, Category::Unexplained, Category::Right), DEFENSIBLE],
            false,
        );
        assert_eq!(
            counts.best,
            LayerCounts { whole: [0, 0, 1, 0, 0], key: [1, 0, 0, 0, 0], chord: [1, 0, 0, 0, 0] }
        );
    }

    #[test]
    fn the_readings_after_the_first_are_alternatives() {
        let mut counts = OfferedCounts::default();
        counts.add_frame(&[DEFENSIBLE, UNEXPLAINED], false);
        assert_eq!(counts.alternatives.whole, [0, 0, 0, 0, 1]);
    }

    #[test]
    fn every_reading_counts_whatever_its_rank() {
        let mut counts = OfferedCounts::default();
        counts.add_frame(&[DEFENSIBLE, UNEXPLAINED], false);
        assert_eq!(counts.every.whole, [0, 0, 1, 0, 1]);
    }

    #[test]
    fn a_frame_with_nothing_offered_is_unexplained() {
        let mut counts = OfferedCounts::default();
        counts.add_frame(&[], false);
        assert_eq!(counts.best.whole, [0, 0, 0, 0, 1]);
    }

    #[test]
    fn an_unexplained_reading_ahead_of_a_defensible_one_is_misordered() {
        assert!(is_misordered(&[UNEXPLAINED, DEFENSIBLE]));
    }

    #[test]
    fn an_unexplained_reading_after_a_defensible_one_is_in_order() {
        assert!(!is_misordered(&[DEFENSIBLE, UNEXPLAINED]));
    }

    fn counts(frames: &[&[OfferedVerdict]]) -> OfferedCounts {
        let mut counts = OfferedCounts::default();
        frames.iter().for_each(|verdicts| counts.add_frame(verdicts, false));
        counts
    }

    #[test]
    fn each_frame_records_its_order() {
        let counts = counts(&[&[], &[UNEXPLAINED], &[DEFENSIBLE, UNEXPLAINED], &[UNEXPLAINED, DEFENSIBLE]]);
        assert_eq!(counts.moments, "2.1a1u");
    }

    #[test]
    fn frames_alike_are_written_as_one_run() {
        let counts = counts(&[&[DEFENSIBLE][..]; 12]);
        assert_eq!(counts.moments, "12a");
        assert_eq!(moments(&counts.moments).map(|m| m.len()), Some(12));
    }

    #[test]
    fn an_acceptable_reading_gained_behind_an_unexplained_one_does_not_count_against_the_change() {
        let before = counts(&[&[UNEXPLAINED]]);
        let after = counts(&[&[UNEXPLAINED, DEFENSIBLE]]);
        assert_eq!(misordered_where_other_acceptable(&after, &before), Some((0, 0)));
    }

    #[test]
    fn an_acceptable_reading_pushed_behind_an_unexplained_one_counts_against_the_change() {
        let before = counts(&[&[DEFENSIBLE]]);
        let after = counts(&[&[UNEXPLAINED, DEFENSIBLE]]);
        assert_eq!(misordered_where_other_acceptable(&after, &before), Some((1, 0)));
    }

    #[test]
    fn a_moment_misordered_in_both_runs_counts_on_both_sides() {
        let both = counts(&[&[UNEXPLAINED, DEFENSIBLE]]);
        assert_eq!(misordered_where_other_acceptable(&both, &both), Some((1, 1)));
    }

    #[test]
    fn merged_counts_keep_no_moments() {
        let mut merged = OfferedCounts::default();
        merged.merge(&counts(&[&[DEFENSIBLE]]));
        assert_eq!(merged.moments, "");
    }

    #[test]
    fn a_run_without_moments_cannot_be_paired() {
        let after = counts(&[&[DEFENSIBLE]]);
        let older = OfferedCounts { moments: String::new(), ..after.clone() };
        assert_eq!(misordered_where_other_acceptable(&after, &older), None);
    }
}
