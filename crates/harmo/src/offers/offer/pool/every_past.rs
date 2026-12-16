//! The pasts kept beside a stored hypothesis, at their standing.

use crate::engine::merged::Merged;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;

/// Returns the pasts kept beside a stored hypothesis, each standing as far below it as its history scored below the
/// history the hypothesis grew from at the slice before, or level with it where the past scored higher there and led
/// into the state less well.
#[track_caller]
pub fn pasts_into<'a>(heard: &'a Heard<'a>, point: KeyHypothesisId) -> impl Iterator<Item = Merged> + 'a {
    crate::engine::unscored::touched("past deficits");
    let parent = Some(heard.parent_of(point)).filter(|&p| p != KeyHypothesisId::NONE).map(|p| heard.score(p));
    let deficit =
        move |past: KeyHypothesisId| parent.map_or(0.0, |parent| (parent - heard.score(past)).max(0.0));
    heard.merged().pasts_of(point).map(move |past| Merged { hypothesis: past, deficit: deficit(past) })
}
