//! Every past of a moment kept by the search that holds a listener state, found in one sweep back from the report
//! point.

use crate::engine::fast_hash::FastHashMap;
use crate::engine::merged::Merged;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;

/// Returns every past merged, after the moment, into a hypothesis on the path of one of `held`, and those merged
/// into them in turn, each with the hypothesis it was merged into where it is first reached. The hypotheses stored
/// after the moment are visited latest first, each once: a hypothesis is stored after its parent and its pasts, so
/// every way to it has been followed by the time it is reached. No past stands above another: the search that holds
/// a listener state computes no score.
pub fn every_past(heard: &Heard, held: &[KeyHypothesisId]) -> FastHashMap<KeyHypothesisId, KeyHypothesisId> {
    let after = heard.first_stored_after(heard.now());
    let end = held.iter().map(|h| h.0 + 1).max().unwrap_or(after).max(after);
    let mut on_path = vec![false; (end - after) as usize];
    let reach = |on_path: &mut [bool], hypothesis: KeyHypothesisId| {
        if let Some(seen) = hypothesis.0.checked_sub(after).and_then(|at| on_path.get_mut(at as usize)) {
            *seen = true;
        }
    };
    for &hypothesis in held {
        reach(&mut on_path, hypothesis);
    }
    let mut pasts: FastHashMap<KeyHypothesisId, KeyHypothesisId> = FastHashMap::default();
    for at in (0..on_path.len()).rev() {
        if !on_path[at] {
            continue;
        }
        let point = KeyHypothesisId::new(after + at as u32);
        reach(&mut on_path, heard.parent_of(point));
        for past in heard.merged().pasts_of(point) {
            reach(&mut on_path, past);
            pasts.entry(past).or_insert(point);
        }
    }
    pasts
}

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
