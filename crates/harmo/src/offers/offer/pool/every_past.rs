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
