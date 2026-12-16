//! The readings of the piece in which each reading offered at a moment is judged, whatever the order in which it is
//! listed (docs/measures.md, "Keeping a change").
//!
//! The rules that look at a label's neighbours, such as a brief chord left inside the chord around it, a cadential
//! six-four and its resolution, a tonicization, or a change of key placed at another chord, judge a label within a
//! reading of the piece. A reading offered at a moment is the label that a hypothesis held at the judging point gives
//! the moment: the label is judged within that hypothesis's own reading of the piece up to the judging point (`Path`),
//! never beside labels that other readings give.

use std::sync::Arc;

use crate::equivalence::detail::JudgedReading;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::Analysis;
use harmo::heard::Heard;
use harmo::score::frames::FRAME;
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;

/// A reading of the piece as one reading held at the judging point hears it: its label over each run of frames, in
/// order and next to each other, from far enough back for the rules that look at a label's neighbours up to the
/// judging point. It gives no label before its first run or after its last.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub runs: Vec<(usize, usize, Label)>,
}

impl Path {
    /// Returns the path that gives `labels` at each frame, the whole piece.
    pub fn of_sequence(labels: &[Option<Label>]) -> Path {
        let mut runs: Vec<(usize, usize, Label)> = Vec::new();
        for (frame, label) in labels.iter().enumerate() {
            let Some(label) = *label else { continue };
            match runs.last_mut() {
                Some((_, end, last)) if *end == frame && *last == label => *end = frame + 1,
                _ => runs.push((frame, frame + 1, label)),
            }
        }
        Path { runs }
    }

    /// The first frame and one past the last frame that the path covers.
    fn bounds(&self) -> (usize, usize) {
        (self.runs.first().map_or(0, |r| r.0), self.runs.last().map_or(0, |r| r.1))
    }
}

/// A reading offered at a moment: its label, and the readings of the piece it is judged within, the best verdict
/// counting: the reading of the hypothesis it is offered from.
#[derive(Clone, Debug)]
pub struct Offer {
    pub label: Label,
    pub paths: Vec<Arc<Path>>,
}

impl Offer {
    /// Returns the labels offered at each frame, each judged alone over the run of frames where it is offered, with
    /// no labels around it: for lists that come with no reading held.
    pub fn alone(offered: &[Vec<Label>]) -> Vec<Vec<Offer>> {
        let mut paths: Vec<Vec<Offer>> = Vec::with_capacity(offered.len());
        for (frame, labels) in offered.iter().enumerate() {
            let mut at: Vec<Offer> = Vec::with_capacity(labels.len());
            for &label in labels {
                let before = frame.checked_sub(1).and_then(|f| paths[f].iter().find(|o| o.label == label));
                let path = match before {
                    Some(offer) => offer.paths[0].clone(),
                    None => {
                        let end = (frame..offered.len()).find(|&f| !offered[f].contains(&label));
                        Arc::new(Path { runs: vec![(frame, end.unwrap_or(offered.len()), label)] })
                    }
                };
                at.push(Offer { label, paths: vec![path] });
            }
            paths.push(at);
        }
        paths
    }

    /// Returns one reading offered at each frame, all from one reading of the piece: `labels`.
    pub fn sequence(labels: &[Option<Label>]) -> Vec<Vec<Offer>> {
        let path = Arc::new(Path::of_sequence(labels));
        labels
            .iter()
            .map(|label| label.iter().map(|&label| Offer { label, paths: vec![path.clone()] }).collect())
            .collect()
    }
}

/// The paths of the readings held at the judging point of one moment, each found once.
pub struct HeldPaths<'a> {
    heard: Heard<'a>,
    analysis: &'a Analysis,
    /// The first frame of each slice, as `first_frames` gives them.
    first_frames: &'a [usize],
    /// How many frames before the moment the rules that look at a label's neighbours look.
    reach: usize,
    found: Vec<(KeyHypothesisId, Path)>,
}

impl<'a> HeldPaths<'a> {
    pub fn new(
        heard: Heard<'a>,
        analysis: &'a Analysis,
        (first_frames, reach): (&'a [usize], usize),
    ) -> Self {
        HeldPaths { heard, analysis, first_frames, reach, found: Vec::new() }
    }

    /// Returns the paths of `holders`, each with `label` in place of its own over the chord the moment lies in, each
    /// distinct path once. Where no holder gives the moment a chord, the label stands alone over the moment.
    pub fn giving(
        &mut self,
        holders: impl IntoIterator<Item = KeyHypothesisId>,
        label: Label,
    ) -> Vec<Arc<Path>> {
        let now = self.heard.now();
        let moment = (self.first_frames[now], self.first_frames[now + 1]);
        let mut paths: Vec<Arc<Path>> = Vec::new();
        for hypothesis in holders {
            let path = with_label(self.path_of(hypothesis), label, moment);
            if !paths.iter().any(|seen| **seen == path) {
                paths.push(Arc::new(path));
            }
        }
        if paths.is_empty() {
            paths.push(Arc::new(Path { runs: vec![(moment.0, moment.1, label)] }));
        }
        paths
    }

    fn path_of(&mut self, hypothesis: KeyHypothesisId) -> &Path {
        let index = match self.found.iter().position(|(h, _)| *h == hypothesis) {
            Some(index) => index,
            None => {
                let path = path_back(&self.heard, self.analysis, hypothesis, (self.first_frames, self.reach));
                self.found.push((hypothesis, path));
                self.found.len() - 1
            }
        };
        &self.found[index].1
    }
}

/// Returns the path of the hypothesis: its segments back to the first that begins `reach` frames or more before the
/// moment, and one more, up to the last slice heard.
fn path_back(
    heard: &Heard,
    analysis: &Analysis,
    hypothesis: KeyHypothesisId,
    (first_frames, reach): (&[usize], usize),
) -> Path {
    let reach_back = first_frames[heard.now()].saturating_sub(reach);
    let mut end = first_frames[heard.last() + 1];
    let mut runs: Vec<(usize, usize, Label)> = Vec::new();
    let mut before_reach = 0;
    for id in heard.path_back(hypothesis) {
        let segment = analysis.layers.segment(id);
        let start = first_frames[segment.heard.start as usize];
        if start < end {
            runs.push((start, end, segment.label()));
        }
        end = end.min(start);
        if start <= reach_back {
            before_reach += 1;
            if before_reach == 2 {
                break;
            }
        }
    }
    runs.reverse();
    Path { runs }
}

/// Returns the path with `label` over the run that the moment's first frame lies in, or over the moment's frames
/// where the path gives none there.
fn with_label(path: &Path, label: Label, (start, end): (usize, usize)) -> Path {
    let mut path = path.clone();
    match path.runs.iter_mut().find(|(first, past, _)| (*first..*past).contains(&start)) {
        Some(run) => run.2 = label,
        None => {
            let at = path.runs.partition_point(|run| run.0 < start);
            let end = path.runs.get(at).map_or(end, |next| end.min(next.0));
            path.runs.insert(at, (start, end, label));
        }
    }
    path
}

/// Returns the first frame of each slice, and past the last slice, `count`: the frames a slice covers as
/// `frame_slices` gives them.
pub fn first_frames(slices: &[Slice], count: usize) -> Vec<usize> {
    let first = |slice: &Slice| (((slice.start - 1e-6) / FRAME).ceil().max(0.0) as usize).min(count);
    let mut frames: Vec<usize> = slices.iter().map(first).collect();
    if let Some(frame) = frames.first_mut() {
        *frame = 0;
    }
    frames.push(count);
    frames
}

/// Judges each label offered at each frame within the readings it is judged within (`Offer::paths`), and keeps the
/// best verdict by `best`, so that the verdict does not depend on the order in which the labels or the readings are
/// listed. `judge(reading, frame, index)` judges `offered[frame][index]` within one reading. A frame that
/// `judge` leaves without a verdict has `None`.
pub fn judge_in_contexts<T: Copy>(
    offered: &[Vec<Offer>],
    judge: &dyn Fn(&JudgedReading, usize, usize) -> Option<T>,
    best: &dyn Fn(T, T) -> T,
) -> Vec<Vec<Option<T>>> {
    let count = offered.len();
    let mut verdicts: Vec<Vec<Option<T>>> = offered.iter().map(|at| vec![None; at.len()]).collect();
    let mut buffer: Vec<Option<Label>> = vec![None; count];
    let holds = |offer: &Offer, label: Label, path: &Arc<Path>| {
        offer.label == label && offer.paths.iter().any(|p| Arc::ptr_eq(p, path))
    };
    for frame in 0..count {
        for offer in &offered[frame] {
            for path in &offer.paths {
                let before = frame.checked_sub(1).map(|f| &offered[f]);
                if before.is_some_and(|at| at.iter().any(|o| holds(o, offer.label, path))) {
                    continue;
                }
                // The frames from here on at which this label is offered from this reading held.
                let mut end = frame + 1;
                while end < count && offered[end].iter().any(|o| holds(o, offer.label, path)) {
                    end += 1;
                }
                let (low, high) = path.bounds();
                let (low, high) = (low.min(count), high.min(count));
                for &(start, stop, label) in &path.runs {
                    buffer[start.min(count)..stop.min(count)].fill(Some(label));
                }
                let reading = JudgedReading::within(&buffer, (low, high));
                for at in frame..end {
                    for (i, _) in offered[at].iter().enumerate().filter(|(_, o)| holds(o, offer.label, path))
                    {
                        if let Some(verdict) = judge(&reading, at, i) {
                            verdicts[at][i] = Some(verdicts[at][i].map_or(verdict, |old| best(old, verdict)));
                        }
                    }
                }
                drop(reading);
                buffer[low..high].fill(None);
            }
        }
    }
    verdicts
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
    fn a_label_is_judged_within_the_reading_that_gives_it() {
        let (c, f, g) = (label("C"), label("F"), label("G"));
        let one = Arc::new(Path { runs: vec![(0, 1, c), (1, 3, g)] });
        let other = Arc::new(Path { runs: vec![(0, 2, f), (2, 3, g)] });
        let offered = vec![
            vec![
                Offer { label: c, paths: vec![one.clone()] },
                Offer { label: f, paths: vec![other.clone()] },
            ],
            vec![
                Offer { label: g, paths: vec![one.clone()] },
                Offer { label: f, paths: vec![other.clone()] },
            ],
            vec![Offer { label: g, paths: vec![one.clone(), other.clone()] }],
        ];
        let judge = |reading: &JudgedReading, frame: usize, _: usize| Some(reading.span_at(frame));
        let first = |a: (usize, usize), _| a;
        let verdicts = judge_in_contexts(&offered, &judge, &first);
        // G is held from frame 1 by its own reading, not from frame 2 as the other reading holds it.
        assert_eq!(verdicts[1], vec![Some((1, 3)), Some((0, 2))]);
    }

    #[test]
    fn labels_offered_alone_hold_over_their_own_run() {
        let (c, g) = (label("C"), label("G"));
        let offered = vec![vec![c], vec![c, g], vec![g]];
        let judge = |reading: &JudgedReading, frame: usize, _: usize| Some(reading.span_at(frame));
        let first = |a: (usize, usize), _| a;
        assert_eq!(
            judge_in_contexts(&Offer::alone(&offered), &judge, &first)[1],
            vec![Some((0, 2)), Some((1, 3))]
        );
    }
}
