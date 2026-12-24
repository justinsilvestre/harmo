//! The readings of the piece in which each reading offered at a moment is judged, whatever the order in which it is
//! listed (docs/measures.md, "Keeping a change").
//!
//! The rules that look at a label's neighbours, such as a brief chord left inside the chord around it, a cadential
//! six-four and its resolution, a tonicization, or a change of key placed at another chord, judge a label within a
//! reading of the piece. A reading offered at a moment is the label that a hypothesis held there gives the moment: the
//! label is judged within that hypothesis's own reading of the piece (`Path`), as it came to the moment and as it went on
//! from there up to the judging point (`offered::ways`), never beside labels that other readings give.

use crate::equivalence::detail::{Answer, JudgedReading};
use crate::offered::ways::{Asked, Kept, Ways};
use crate::runner::{BenchPiece, EvalConfig};
use harmo::engine::fast_hash::FastHashMap;
use harmo::engine::model::KeyHypothesisId;
use harmo::heard::Heard;
use harmo::offers::offer::pool::OfferPool;
use harmo::score::frames::FRAME;
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;
use std::cell::RefCell;
use std::sync::Arc;

/// A reading of the piece as one hypothesis hears it: its label over each run of frames, in order and next to each other,
/// as far on either side of a moment as the rules that look at a label's neighbours look, and never past the judging
/// point. It gives no label before its first run or after its last.
///
/// The readings of the piece that a label is judged within mostly differ on one side of its chord only, so the runs are kept in
/// stretches that several paths may share: thousands of paths may be held for one moment.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Path {
    /// The runs before the chord, the chord and the runs after it.
    stretches: [Stretch; 3],
}

/// Runs of frames, next to each other, each with its first frame, one past its last and its label.
pub type Stretch = Arc<[(usize, usize, Label)]>;

impl Path {
    pub fn new(before: Stretch, chord: Stretch, after: Stretch) -> Path {
        Path { stretches: [before, chord, after] }
    }

    /// Returns the path with these runs.
    pub fn of(runs: Vec<(usize, usize, Label)>) -> Path {
        Path::new(Stretch::default(), runs.into(), Stretch::default())
    }

    fn runs(&self) -> impl DoubleEndedIterator<Item = &(usize, usize, Label)> {
        self.stretches.iter().flat_map(|stretch| stretch.iter())
    }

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
        Path::of(runs)
    }

    /// The first frame and one past the last frame that the path covers.
    fn bounds(&self) -> (usize, usize) {
        (self.runs().next().map_or(0, |r| r.0), self.runs().next_back().map_or(0, |r| r.1))
    }
}

/// A reading offered at a moment: its label, and the readings of the piece it is judged within, the best verdict
/// counting. Each gives the moment the label.
#[derive(Clone, Debug)]
pub struct Offer {
    pub label: Label,
    pub paths: Arc<[Path]>,
}

impl Offer {
    /// Reports whether this is the same label, judged within the same paths, as where it is offered at each frame of a moment.
    pub fn is(&self, other: &Offer) -> bool {
        self.label == other.label && Arc::ptr_eq(&self.paths, &other.paths)
    }

    /// Returns the labels offered at each frame, each judged alone over the run of frames where it is offered, with
    /// no labels around it: for lists that come with no reading held.
    pub fn alone(offered: &[Vec<Label>]) -> Vec<Vec<Offer>> {
        let mut paths: Vec<Vec<Offer>> = Vec::with_capacity(offered.len());
        for (frame, labels) in offered.iter().enumerate() {
            let mut at: Vec<Offer> = Vec::with_capacity(labels.len());
            for &label in labels {
                let before = frame.checked_sub(1).and_then(|f| paths[f].iter().find(|o| o.label == label));
                let paths = match before {
                    Some(offer) => offer.paths.clone(),
                    None => {
                        let end = (frame..offered.len()).find(|&f| !offered[f].contains(&label));
                        [Path::of(vec![(frame, end.unwrap_or(offered.len()), label)])].into()
                    }
                };
                at.push(Offer { label, paths });
            }
            paths.push(at);
        }
        paths
    }

    /// Returns one reading offered at each frame, all from one reading of the piece: `labels`.
    pub fn sequence(labels: &[Option<Label>]) -> Vec<Vec<Offer>> {
        let paths: Arc<[Path]> = [Path::of_sequence(labels)].into();
        labels
            .iter()
            .map(|label| label.iter().map(|&label| Offer { label, paths: paths.clone() }).collect())
            .collect()
    }
}

/// The paths of the readings offered at one moment.
pub struct HeldPaths<'a> {
    ways: Option<Ways<'a>>,
    /// The frames of the moment.
    moment: (usize, usize),
    /// What `offer` returned, by the holders and the label.
    offers: FastHashMap<(Vec<KeyHypothesisId>, Label), Offer>,
}

impl<'a> HeldPaths<'a> {
    /// `pool` is the one that the readings are offered from, `first_frames` is what `first_frames` gives, and `kept` was
    /// given for the moments before, judged from the same point of the same piece, or is new.
    pub fn new(
        heard: Heard<'a>,
        pool: Option<&'a OfferPool>,
        first_frames: &'a [usize],
        (piece, config, kept): (&'a BenchPiece, &EvalConfig, &'a mut Kept),
    ) -> Self {
        let moment = (first_frames[heard.now()], first_frames[heard.now() + 1]);
        let judging = config.judging();
        let asked = || Asked::at(moment, piece, (judging.pivot_frames, judging.detail_frames));
        // A moment too short to fill a frame is judged nowhere.
        let futures = pool.and_then(OfferPool::futures).filter(|_| moment.0 < moment.1);
        let ways = futures.map(|futures| Ways::new(heard, futures, first_frames, (asked(), kept)));
        HeldPaths { ways, moment, offers: FastHashMap::default() }
    }

    /// Returns `label` offered at the moment, judged within the readings of the piece of each of `holders`, with `label`
    /// over the chord the moment lies in (`Ways::paths`). Where no holder gives the moment a chord, the label stands alone
    /// over the moment.
    pub fn offer(&mut self, holders: &[KeyHypothesisId], label: Label) -> Offer {
        let HeldPaths { ways, moment, offers } = self;
        let offer = offers.entry((holders.to_vec(), label)).or_insert_with(|| {
            let mut paths = ways.as_mut().map(|ways| ways.paths(holders, label)).unwrap_or_default();
            if paths.is_empty() {
                paths.push(Path::of(vec![(moment.0, moment.1, label)]));
            }
            Offer { label, paths: paths.into() }
        });
        offer.clone()
    }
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

/// Returns the better of two verdicts, and says whether no other betters one.
pub type Best<'a, T> = (&'a dyn Fn(T, T) -> T, &'a dyn Fn(&T) -> bool);

thread_local! {
    /// The labels of the path being judged at each frame of the piece, and none elsewhere, kept from one moment to the next:
    /// a piece is judged a moment at a time.
    static LABELS: RefCell<Vec<Option<Label>>> = const { RefCell::new(Vec::new()) };
}

/// Judges each label offered at each frame within the readings it is judged within (`Offer::paths`), and keeps the
/// best verdict by `best`, so that the verdict does not depend on the order in which the labels or the readings are
/// listed. `offered` holds what is offered from frame `first` on, in a piece of `count` frames.
/// `judge(reading, frame, index)` judges the label at the index of those offered at the frame of the piece within one
/// reading, reading it only through the methods of `JudgedReading`. A frame that `judge` leaves without a verdict has `None`.
///
/// A label is judged once for each distinct context it stands in: where a reading answers every question that the
/// judging of the label at the frame put to another reading as that one did (`JudgedReading::answers_alike`), the
/// judging would go the same way and reach the same verdict, so it is not judged again. `best` must keep a verdict
/// met twice. Nor is a label judged further once its verdict is one that `is_best` says no other betters.
pub fn judge_in_contexts<T: Copy>(
    offered: &[Vec<Offer>],
    (first, count): (usize, usize),
    judge: &dyn Fn(&JudgedReading, usize, usize) -> Option<T>,
    (best, is_best): Best<T>,
) -> Vec<Vec<Option<T>>> {
    let mut verdicts: Vec<Vec<Option<T>>> = offered.iter().map(|at| vec![None; at.len()]).collect();
    let mut buffer = LABELS.take();
    if buffer.len() < count {
        buffer.resize(count, None);
    }
    // For each frame from the one being judged on, and each label offered there, the answers that the judging of
    // the label read from each distinct context met so far.
    let mut contexts: std::collections::VecDeque<Vec<Vec<Vec<Answer>>>> = std::collections::VecDeque::new();
    for frame in 0..offered.len() {
        if frame > 0 {
            contexts.pop_front();
        }
        for offer in &offered[frame] {
            let before = frame.checked_sub(1).map(|f| &offered[f]);
            if before.is_some_and(|at| at.iter().any(|other| other.is(offer))) {
                continue;
            }
            // The frames from here on at which this reading is offered.
            let mut end = frame + 1;
            while end < offered.len() && offered[end].iter().any(|other| other.is(offer)) {
                end += 1;
            }
            while contexts.len() < end - frame {
                let at = frame + contexts.len();
                contexts.push_back(vec![Vec::new(); offered[at].len()]);
            }
            for path in offer.paths.iter() {
                let (low, high) = path.bounds();
                for &(start, stop, label) in path.runs() {
                    buffer[start.min(count)..stop.min(count)].fill(Some(label));
                }
                let (low, high) = (low.min(count), high.min(count));
                let reading = JudgedReading::within(&buffer[..count], (low, high));
                for at in frame..end {
                    for (i, _) in offered[at].iter().enumerate().filter(|(_, other)| other.is(offer)) {
                        if verdicts[at][i].as_ref().is_some_and(is_best) {
                            continue;
                        }
                        let met = &mut contexts[at - frame][i];
                        if met.iter().any(|answers| reading.answers_alike(answers)) {
                            continue;
                        }
                        reading.record();
                        let verdict = judge(&reading, first + at, i);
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
    LABELS.set(buffer);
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
        let one = Path::of(vec![(0, 1, c), (1, 3, g)]);
        let other = Path::of(vec![(0, 2, f), (2, 3, g)]);
        let offer =
            |label: Label, paths: &[&Path]| Offer { label, paths: paths.iter().copied().cloned().collect() };
        let offered = vec![
            vec![offer(c, &[&one]), offer(f, &[&other])],
            vec![offer(g, &[&one]), offer(f, &[&other])],
            vec![offer(g, &[&one, &other])],
        ];
        let judge = |reading: &JudgedReading, frame: usize, _: usize| Some(reading.span_at(frame));
        let first = |a: (usize, usize), _| a;
        let verdicts = judge_in_contexts(&offered, (0, 3), &judge, (&first, &|_| false));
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
            judge_in_contexts(&Offer::alone(&offered), (0, 3), &judge, (&first, &|_| false))[1],
            vec![Some((0, 2)), Some((1, 3))]
        );
    }
}
