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

/// Returns, for each hypothesis stored from the moment on that leads to one of `held` (as its parent, or as a past
/// merged into it), the last slice up to which the chord it ends in goes on as heard: in some history that grows from
/// it, to the report point at most. A past merged into a state leaves that state's history to go on as its own
/// (principle 5), so its chord goes on where the state's does: where the state extends the chord it held, the past's
/// chord, the same, goes on with it; where the state opens a chord at the merge, the past's chord ended at the slice
/// before. The hypotheses stored after the moment are visited latest first, each once, as `every_past` visits them.
pub fn chord_ends(heard: &Heard, held: &[KeyHypothesisId]) -> FastHashMap<KeyHypothesisId, usize> {
    let now = heard.now();
    let low = if now == 0 { 0 } else { heard.first_stored_after(now - 1) };
    let high = held.iter().map(|h| h.0 + 1).max().unwrap_or(low).max(low);
    let mut ends: Vec<Option<usize>> = vec![None; (high - low) as usize];
    let reach = |ends: &mut [Option<usize>], hypothesis: KeyHypothesisId, end: usize| {
        if let Some(slot) = hypothesis.0.checked_sub(low).and_then(|at| ends.get_mut(at as usize)) {
            *slot = Some(slot.map_or(end, |known| known.max(end)));
        }
    };
    for &hypothesis in held {
        reach(&mut ends, hypothesis, heard.last());
    }
    let mut slice = heard.last();
    for at in (0..ends.len()).rev() {
        let Some(end) = ends[at] else { continue };
        let point = KeyHypothesisId::new(low + at as u32);
        while slice > 0 && heard.first_stored_after(slice - 1) > point.0 {
            slice -= 1;
        }
        let segment = heard.segment(point).heard;
        let goes_on = segment.start as usize != slice;
        let parent = heard.parent_of(point);
        if parent != KeyHypothesisId::NONE {
            let same = heard.segment(parent).heard.start == segment.start;
            reach(&mut ends, parent, if same { end } else { slice.saturating_sub(1) });
        }
        for past in heard.merged().pasts_of(point) {
            let same = goes_on && heard.segment(past).heard.chord == segment.chord;
            reach(&mut ends, past, if same { end } else { slice.saturating_sub(1) });
        }
    }
    let ids = (low..high).map(KeyHypothesisId::new);
    ids.zip(ends).filter_map(|(id, end)| end.map(|end| (id, end))).collect()
}
