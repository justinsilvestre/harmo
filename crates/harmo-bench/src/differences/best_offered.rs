//! The best of the readings offered at each frame, by practical verdict, and the error kinds of the frames
//! where no reading offered is acceptable.

use super::frame_runs::key_run_lengths;
use super::piece::context::PieceContext;
use super::piece::errors::{WrongFrame, add_span, classify_reading};
use super::settled_offers::SettledOffers;
use super::spans::group_spans;
use super::tally::{ErrorTally, KindTally, merge_kinds};
use crate::practical::Category;
use crate::practical::counts::CategoryCounts;
use harmo::theory::label::Label;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize)]
pub struct BestOfferedTally {
    /// Frames that the main expert labels.
    pub frames: u64,
    /// Frames by the best verdict among the readings offered there; a frame with nothing offered is unexplained.
    pub best: CategoryCounts,
    /// The frames where no reading offered is acceptable, by the error kind of the first reading offered.
    pub kinds: BTreeMap<String, KindTally>,
}

impl BestOfferedTally {
    pub fn merge(&mut self, other: &BestOfferedTally) {
        self.frames += other.frames;
        self.best.iter_mut().zip(other.best).for_each(|(count, extra)| *count += extra);
        merge_kinds(&mut self.kinds, &other.kinds);
    }

    pub fn unacceptable(&self) -> u64 {
        self.best[Category::Unexplained as usize]
    }
}

pub fn tally_best_offered(context: &PieceContext, offers: &SettledOffers) -> BestOfferedTally {
    let mut tally = BestOfferedTally::default();
    let mut unacceptable = vec![false; offers.offered.len()];
    for (frame, (_, verdicts)) in offers.labelled_frames() {
        let best = verdicts.iter().map(|v| v.kind.category()).min().unwrap_or(Category::Unexplained);
        tally.frames += 1;
        tally.best[best as usize] += 1;
        unacceptable[frame] = !best.is_acceptable();
    }
    let first: Vec<Option<Label>> = offers.offered.iter().map(|labels| labels.first().copied()).collect();
    tally.kinds = tally_reading_kinds(context, &first, &unacceptable);
    tally
}

/// Assigns each frame marked wrong to an error kind, judging the reading `frames` against the main expert.
fn tally_reading_kinds(
    context: &PieceContext,
    frames: &[Option<Label>],
    wrong: &[bool],
) -> BTreeMap<String, KindTally> {
    let main = context.main_frames();
    let key_runs = key_run_lengths(main, frames);
    let classify = |frame: usize| {
        let expert = main[frame].as_ref().filter(|_| wrong[frame])?;
        let kind = classify_reading(context, (frames, &key_runs), frame, (expert, frames[frame].as_ref()));
        Some((frame, (kind, *expert, frames[frame])))
    };
    let records: Vec<(usize, WrongFrame)> = (0..wrong.len()).filter_map(classify).collect();
    let mut tally = ErrorTally::default();
    group_spans(&records).iter().for_each(|span| add_span(&mut tally, context, span));
    tally.kinds
}
