//! The readings of the piece in which each reading offered at a moment is judged, whatever the order in which it is
//! listed (docs/measures.md, "Keeping a change").
//!
//! The rules that look at a label's neighbours, such as a brief chord left inside the chord around it, a cadential
//! six-four and its resolution, a tonicization, or a change of key placed at another chord, judge a label within a
//! reading of the piece. A reading offered at a moment is the label that a hypothesis held at the judging point gives
//! the moment: the label is judged within that hypothesis's own reading of the piece up to the judging point (`Path`),
//! never beside labels that other readings give.

use std::sync::Arc;

use crate::equivalence::detail::{Answer, JudgedReading};
use harmo::engine::fast_hash::FastHashMap;
use harmo::engine::history::withheld_from;
use harmo::engine::model::{KeyHypothesisId, KeySegment};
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
/// counting: the reading of each hypothesis held that gives it the moment.
#[derive(Clone, Debug)]
pub struct Offer {
    pub label: Label,
    pub paths: Vec<Arc<Path>>,
    /// Where set, the frames of the moment: the label stands in each path in place of the path's own over the run
    /// the moment's first frame lies in, or over the moment's frames where the path gives none there (`with_label`).
    /// The paths of a moment are so shared by the labels offered there.
    pub moment: Option<(usize, usize)>,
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
                at.push(Offer { label, paths: vec![path], moment: None });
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
            .map(|label| {
                label.iter().map(|&label| Offer { label, paths: vec![path.clone()], moment: None }).collect()
            })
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
    /// The path of each hypothesis met so far, equal paths shared.
    found: FastHashMap<KeyHypothesisId, Arc<Path>>,
    distinct: Vec<Arc<Path>>,
}

impl<'a> HeldPaths<'a> {
    pub fn new(
        heard: Heard<'a>,
        analysis: &'a Analysis,
        (first_frames, reach): (&'a [usize], usize),
    ) -> Self {
        HeldPaths {
            heard,
            analysis,
            first_frames,
            reach,
            found: FastHashMap::default(),
            distinct: Vec::new(),
        }
    }

    /// Returns `label` offered at the moment, judged within the path of each of `holders`, with `label` in place of
    /// its own over the chord the moment lies in, each distinct path once. Where no holder gives the moment a chord,
    /// the label stands alone over the moment.
    pub fn offer(&mut self, holders: impl IntoIterator<Item = KeyHypothesisId>, label: Label) -> Offer {
        let now = self.heard.now();
        let moment = (self.first_frames[now], self.first_frames[now + 1]);
        let mut paths: Vec<Arc<Path>> = Vec::new();
        for hypothesis in holders {
            let path = self.path_of(hypothesis);
            if !paths.iter().any(|seen| Arc::ptr_eq(seen, &path)) {
                paths.push(path);
            }
        }
        if paths.is_empty() {
            paths.push(Arc::new(Path { runs: Vec::new() }));
        }
        Offer { label, paths, moment: Some(moment) }
    }

    /// The music heard at the judging point.
    pub fn heard(&self) -> &Heard<'a> {
        &self.heard
    }

    fn path_of(&mut self, hypothesis: KeyHypothesisId) -> Arc<Path> {
        if let Some(path) = self.found.get(&hypothesis) {
            return path.clone();
        }
        let path = path_back(&self.heard, self.analysis, hypothesis, (self.first_frames, self.reach));
        let path = match self.distinct.iter().find(|seen| ***seen == path) {
            Some(seen) => seen.clone(),
            None => {
                let path = Arc::new(path);
                self.distinct.push(path.clone());
                path
            }
        };
        self.found.insert(hypothesis, path.clone());
        path
    }
}

/// Returns the path of the hypothesis: its segments back to the first that begins `reach` frames or more before the
/// moment, and one more, up to the last slice heard. A segment that the one after it withholds gives its label
/// only before the slice it is withheld from (`history::withheld_from`), as it gives no reading offered after it.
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
    let mut after: Option<KeySegment> = None;
    for id in heard.path_back(hypothesis) {
        let segment = analysis.layers.segment(id);
        let start = first_frames[segment.heard.start as usize];
        let opening = |next: KeySegment| (next.heard.start as usize, next.heard.chord);
        let withheld = after.and_then(|next| withheld_from(heard.slices(), &segment, opening(next)));
        let until = withheld.map_or(end, |from| end.min(first_frames[from]));
        if start < until {
            runs.push((start, until, segment.label()));
        }
        after = Some(segment);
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

/// Puts `label` over the run of `path` that the moment's first frame lies in, or over the moment's frames where
/// the path gives none there, in `buffer`, which holds the path's labels; returns the frames it covers.
fn with_label(
    buffer: &mut [Option<Label>],
    path: &Path,
    label: Label,
    (start, end): (usize, usize),
) -> (usize, usize) {
    let (first, past) = match path.runs.iter().find(|(first, past, _)| (*first..*past).contains(&start)) {
        Some(&(first, past, _)) => (first, past),
        None => {
            let at = path.runs.partition_point(|run| run.0 < start);
            (start, path.runs.get(at).map_or(end, |next| end.min(next.0)))
        }
    };
    let count = buffer.len();
    buffer[first.min(count)..past.min(count)].fill(Some(label));
    (first, past)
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
/// listed. `judge(reading, frame, index)` judges `offered[frame][index]` within one reading, reading it only
/// through the methods of `JudgedReading`. A frame that `judge` leaves without a verdict has `None`.
///
/// A label is judged once for each distinct context it stands in: where a reading answers every question that the
/// judging of the label at the frame put to another reading as that one did (`JudgedReading::answers_alike`), the
/// judging would go the same way and reach the same verdict, so it is not judged again. `best` must keep a verdict
/// met twice.
pub fn judge_in_contexts<T: Copy>(
    offered: &[Vec<Offer>],
    judge: &dyn Fn(&JudgedReading, usize, usize) -> Option<T>,
    best: &dyn Fn(T, T) -> T,
) -> Vec<Vec<Option<T>>> {
    let count = offered.len();
    let mut verdicts: Vec<Vec<Option<T>>> = offered.iter().map(|at| vec![None; at.len()]).collect();
    let mut buffer: Vec<Option<Label>> = vec![None; count];
    let holds = |offer: &Offer, (label, moment): (Label, Option<(usize, usize)>), path: &Arc<Path>| {
        offer.label == label && offer.moment == moment && offer.paths.iter().any(|p| Arc::ptr_eq(p, path))
    };
    // For each frame from the one being judged on, and each label offered there, the answers that the judging of
    // the label read from each distinct context met so far.
    let mut contexts: std::collections::VecDeque<Vec<Vec<Vec<Answer>>>> = std::collections::VecDeque::new();
    for frame in 0..count {
        if frame > 0 {
            contexts.pop_front();
        }
        for offer in &offered[frame] {
            for path in &offer.paths {
                let before = frame.checked_sub(1).map(|f| &offered[f]);
                if before.is_some_and(|at| at.iter().any(|o| holds(o, (offer.label, offer.moment), path))) {
                    continue;
                }
                // The frames from here on at which this label is offered from this reading held.
                let mut end = frame + 1;
                while end < count && offered[end].iter().any(|o| holds(o, (offer.label, offer.moment), path))
                {
                    end += 1;
                }
                let (mut low, mut high) = path.bounds();
                for &(start, stop, label) in &path.runs {
                    buffer[start.min(count)..stop.min(count)].fill(Some(label));
                }
                if let Some(moment) = offer.moment {
                    let (first, past) = with_label(&mut buffer, path, offer.label, moment);
                    (low, high) =
                        if path.runs.is_empty() { (first, past) } else { (low.min(first), high.max(past)) };
                }
                let (low, high) = (low.min(count), high.min(count));
                let reading = JudgedReading::within(&buffer, (low, high));
                while contexts.len() < end - frame {
                    let at = frame + contexts.len();
                    contexts.push_back(vec![Vec::new(); offered[at].len()]);
                }
                for at in frame..end {
                    for (i, _) in offered[at]
                        .iter()
                        .enumerate()
                        .filter(|(_, o)| holds(o, (offer.label, offer.moment), path))
                    {
                        let met = &mut contexts[at - frame][i];
                        if met.iter().any(|answers| reading.answers_alike(answers)) {
                            continue;
                        }
                        reading.record();
                        let verdict = judge(&reading, at, i);
                        met.push(reading.recorded());
                        if let Some(verdict) = verdict {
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
                Offer { label: c, paths: vec![one.clone()], moment: None },
                Offer { label: f, paths: vec![other.clone()], moment: None },
            ],
            vec![
                Offer { label: g, paths: vec![one.clone()], moment: None },
                Offer { label: f, paths: vec![other.clone()], moment: None },
            ],
            vec![Offer { label: g, paths: vec![one.clone(), other.clone()], moment: None }],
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
