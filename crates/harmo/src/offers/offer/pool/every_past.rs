//! Every past of a moment kept by the search that holds a listener state, found in one sweep back from the report
//! point.

use crate::engine::fast_hash::FastHashMap;
use crate::engine::merged::Merged;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;

/// Returns every past merged, after the moment, into a hypothesis on the path of one of `held` (each given with its
/// score), and those merged into them in turn: each at its best standing over every way it is reached, with the
/// hypothesis it was merged into there. The hypotheses stored after the moment are visited latest first, each once:
/// a hypothesis is stored after its parent and its pasts, so every way to it has been followed by the time it is
/// reached.
pub fn every_past(
    heard: &Heard,
    held: &[(KeyHypothesisId, f32)],
) -> FastHashMap<KeyHypothesisId, (f32, KeyHypothesisId)> {
    let after = heard.first_stored_after(heard.now());
    let end = held.iter().map(|(h, _)| h.0 + 1).max().unwrap_or(after).max(after);
    let mut on_path = vec![f32::NEG_INFINITY; (end - after) as usize];
    let reach = |on_path: &mut [f32], hypothesis: KeyHypothesisId, standing: f32| {
        if let Some(best) = hypothesis.0.checked_sub(after).and_then(|at| on_path.get_mut(at as usize)) {
            *best = best.max(standing);
        }
    };
    for &(hypothesis, score) in held {
        reach(&mut on_path, hypothesis, score);
    }
    let mut pasts: FastHashMap<KeyHypothesisId, (f32, KeyHypothesisId)> = FastHashMap::default();
    for at in (0..on_path.len()).rev() {
        let standing = on_path[at];
        if standing == f32::NEG_INFINITY {
            continue;
        }
        let point = KeyHypothesisId::new(after + at as u32);
        reach(&mut on_path, heard.parent_of(point), standing);
        for past in pasts_into(heard, point) {
            let past_standing = standing - past.deficit;
            reach(&mut on_path, past.hypothesis, past_standing);
            let kept = pasts.entry(past.hypothesis).or_insert((f32::NEG_INFINITY, point));
            if past_standing > kept.0 {
                *kept = (past_standing, point);
            }
        }
    }
    pasts
}

/// Returns the pasts kept beside a stored hypothesis, each standing as far below it as its history scored below the
/// history the hypothesis grew from at the slice before, or level with it where the past scored higher there and led
/// into the state less well.
pub fn pasts_into<'a>(heard: &'a Heard<'a>, point: KeyHypothesisId) -> impl Iterator<Item = Merged> + 'a {
    let parent = Some(heard.parent_of(point)).filter(|&p| p != KeyHypothesisId::NONE).map(|p| heard.score(p));
    let deficit =
        move |past: KeyHypothesisId| parent.map_or(0.0, |parent| (parent - heard.score(past)).max(0.0));
    heard.merged().pasts_of(point).map(move |past| Merged { hypothesis: past, deficit: deficit(past) })
}
