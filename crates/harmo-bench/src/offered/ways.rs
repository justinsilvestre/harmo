//! The ways in which the interpretations that a reading is offered from came to the moment and went on from it
//! (docs/measures.md, "A reading offered, judged as a reading of the piece").
//!
//! A reading is offered from states held at the moment's own slice. Several histories may have come to such a state,
//! and it may have gone on in several ways to a state held at the judging point. Each history with each way on is one
//! reading of the piece, and the reading offered is judged within all of them, the best verdict counting. There are far
//! too many to list (thousands within two bars), so those that can count are found from what the verdicts read. A
//! verdict reads where the chord begins and ends, and a few relations of the label to those around it (`Relation`),
//! each of which counts on its own and only ever makes the verdict better (`practical::kind_against`, with
//! `Refinements::ADOPTED`). So the best verdict is reached in some reading of the piece that holds one relation,
//! whatever else it holds, or in one where the chord begins and ends at certain places. `Ways` finds one reading of the
//! piece for each relation that some reading holds, and one for each pair of places that verdicts tell apart
//! (`Asked::extent`). Beyond the experts' own runs (`Asked::cuts`) it keeps one place for each question, so it can miss a
//! rare better way. Each is a reading that the listener held from end to end, never a mix of several. A test lists every
//! reading of the piece where there are few, and finds the same verdicts (`tests/offered/ways.rs`).

use super::contexts::{Path, Stretch};
use crate::differences::key::split::is_identical_chord;
use crate::equivalence::FrameSounds;
use crate::equivalence::detail::{is_embellishing, is_supported};
use crate::equivalence::six_four::is_dominant_of;
use crate::practical::chord::{allows_dominant, fits_as_well, is_dominant_pair, rests_on_fit};
use crate::runner::BenchPiece;
use crate::surface::fit::PcWeights;
use harmo::engine::fast_hash::{FastHashMap, FastHashSet};
use harmo::engine::model::KeyHypothesisId;
use harmo::heard::Heard;
use harmo::offers::offer::pool::futures::{Futures, Link};
use harmo::pitch::pitch_class;
use harmo::readers::tonicization::tonicized_keys::tonicized_keys;
use harmo::score::frames::LabelRuns;
use harmo::theory::chord::Chord;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::{is_same_but_inversion, is_tonic_six_four};
use harmo::theory::pivot::can_pivot;
use std::cell::RefCell;
use std::rc::Rc;

/// A change of key that an expert makes: where the area of the old key begins, where the new key begins, and where its area
/// ends, in frames.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Change {
    from: Key,
    to: Key,
    start: usize,
    at: usize,
    end: usize,
}

impl Change {
    fn is_common(&self, label: &Label) -> bool {
        can_pivot(label.chord(), self.from, self.to)
    }

    /// The two keys, the one nearer the moment first, where the change is made on one side of it.
    fn keys(&self, direction: Direction) -> (Key, Key) {
        match direction {
            Before => (self.to, self.from),
            After => (self.from, self.to),
        }
    }
}

/// What the verdicts on the labels of one moment ask of the readings of the piece that give them.
pub struct Asked<'a> {
    /// The frames of the moment.
    moment: (usize, usize),
    sounds: &'a FrameSounds,
    /// The labels that each expert gives the piece.
    experts: Vec<&'a [Option<Label>]>,
    /// The runs of the experts' labels that the moment lies in: the notes under both labels tell whether another chord fits
    /// as well (`practical::chord`).
    runs: Vec<((usize, usize), Label)>,
    /// The experts' labels at the moment: a brief chord may lie inside the chord that one names
    /// (`JudgedReading::embellishments_at`).
    labels: Vec<Label>,
    /// The experts' keys at the moment: a label nearby may be applied to one of them (`JudgedReading::tonicizes_near`).
    keys: Vec<Key>,
    /// The keys that the experts hold within reach of the moment: only a reading in one of them can tonicize the expert's key
    /// where the expert modulates to it (`practical::key::KeyVerdict::Tonicization`).
    homes: Vec<Key>,
    /// Those of `keys` that a reading in one of `homes` can tonicize.
    tonicized: Vec<Key>,
    /// The changes of key that an expert makes last before the moment and next after it: the reading may make the same
    /// one on the other side of the moment (`JudgedReading::shares_change`).
    made: Vec<Change>,
    coming: Vec<Change>,
    /// What is asked of the ways before the moment and after it: for each of `tonicized`, for each change that the reading may
    /// make on that side, for each that it may make on the other, and where the chord may end (`Question::is_of_end`).
    questions: [Rc<[Question]>; 2],
    /// The frames beyond which it makes no difference to a verdict where the chord begins or ends, but for the bass there and
    /// the relations that `Question::is_of_end` tells of: those of the experts' runs, or as far as a brief chord may last
    /// from the moment.
    cuts: [usize; 2],
    /// How far from the moment the verdicts look, and how long a brief chord may last, in frames.
    reach: usize,
    brief: usize,
}

/// What a verdict takes from where a chord begins and ends (`practical::chord::chord_verdict`): two places alike in it
/// give a label the same verdict.
type Extent = (Vec<[bool; 3]>, [bool; 2]);

impl<'a> Asked<'a> {
    /// Returns what is asked of the readings of the piece at the frames of `moment`.
    pub fn at(moment: (usize, usize), piece: &'a BenchPiece, (reach, brief): (usize, usize)) -> Asked<'a> {
        let mut asked = Asked {
            moment,
            sounds: &piece.sounds,
            experts: piece.analyses.iter().map(|(_, labels)| labels.as_slice()).collect(),
            runs: vec![],
            labels: vec![],
            keys: vec![],
            homes: vec![],
            tonicized: vec![],
            made: vec![],
            coming: vec![],
            questions: Default::default(),
            cuts: Default::default(),
            reach,
            brief,
        };
        for ((_, labels), equivalents) in piece.analyses.iter().zip(&piece.equivalents) {
            let changes = equivalents.key_changes();
            let near = moment.0.saturating_sub(reach)..(moment.1 + reach).min(labels.len());
            labels[near].iter().for_each(|label| add_new(&mut asked.homes, label.map(|label| label.key)));
            for (frame, label) in labels.iter().enumerate().take(moment.1).skip(moment.0) {
                add_new(&mut asked.labels, *label);
                add_new(&mut asked.runs, label.map(|label| (equivalents.runs().span_at(frame), label)));
                add_new(&mut asked.keys, label.map(|label| label.key));
                let around = changes.around(frame).filter(|_| label.is_some());
                let Some((area, before, after)) = around else { continue };
                let made = before.map(|from| (from, area.key, 0, area.start, area.end));
                let coming = after.map(|to| (area.key, to, area.start, area.end, usize::MAX));
                let change = |(from, to, start, at, end)| Change { from, to, start, at, end };
                add_new(&mut asked.made, made.map(change));
                add_new(&mut asked.coming, coming.map(change));
            }
        }
        let is_left = |key: &Key| asked.homes.iter().any(|home| home != key);
        asked.tonicized = asked.keys.iter().copied().filter(is_left).collect();
        asked.questions = [Before, After].map(|direction| {
            let (made_there, made_here) = match direction {
                Before => (&asked.coming, &asked.made),
                After => (&asked.made, &asked.coming),
            };
            let changes = made_there.iter().map(|&change| Question::Changes(change));
            let stays = made_here.iter().map(|&change| Question::Stays(change));
            let keys = asked.tonicized.iter().map(|&key| Question::Applied(key));
            let entered =
                asked.keys.iter().filter(|_| direction == Before).map(|&key| Question::Entered(key));
            let ends = [Question::Farthest, Question::OverBass, Question::SixFour];
            keys.chain(changes).chain(stays).chain(ends).chain(entered).collect()
        });
        let (first, last) =
            asked.runs.iter().fold(moment, |all, (run, _)| (all.0.min(run.0), all.1.max(run.1)));
        asked.cuts = [first.min(moment.1.saturating_sub(brief)), last.max(moment.0 + brief)];
        asked
    }

    /// Returns what a verdict on `label` takes from the frames that its chord lasts, for each expert's chord at the moment:
    /// whether it fits the notes under both as well, where no other relation joins the two, whether its seventh is heard as
    /// one, and whether they leave the dominant and the leading-tone chord open; and whether its bass is the lowest note where it begins, and whether under another. `sounded` counts the
    /// frames in which each pitch class sounds before each frame.
    fn extent(&self, label: Label, (start, end): (usize, usize), sounded: &[[u32; 12]]) -> Extent {
        // The expert's own chord is right however long it lasts.
        if self.labels.iter().all(|expert| is_identical_chord(expert, &label)) {
            return Extent::default();
        }
        let bass = self.sounds.lowest[start] == Some(pitch_class(label.bass()));
        let is_under_another = self.sounds.sounding[start].count_ones() >= 2;
        let taken = |((first, last), expert): &((usize, usize), Label)| {
            let (from, to) = (start.max(*first), end.min(*last));
            let weights: PcWeights = std::array::from_fn(|pc| f64::from(sounded[to][pc] - sounded[from][pc]));
            let fits = rests_on_fit(expert, &label) && fits_as_well(&label, expert, &weights);
            [
                fits,
                self.sounds.is_seventh_heard(&label, (from, to), *last),
                is_dominant_pair(expert, &label) && allows_dominant(&label, expert, &weights),
            ]
        };
        (self.runs.iter().map(taken).collect(), [bass, bass && is_under_another])
    }

    /// Reports whether nothing is asked of the labels that begin on the far side of the frame but what stands next to the
    /// chord.
    fn is_beyond(&self, frame: usize, direction: Direction) -> bool {
        match direction {
            Before => frame + self.reach < self.moment.0,
            After => frame >= self.moment.1 + self.reach,
        }
    }
}

fn add_new<T: PartialEq>(all: &mut Vec<T>, item: Option<T>) {
    all.extend(item.filter(|item| !all.contains(item)));
}

/// Reports whether a chord after `before` is the tonic of `key`, which `before` tonicizes.
fn is_entered(before: &Label, label: &Label, key: Key) -> bool {
    let labels = [Some(*before), Some(*label)];
    before.tonicized == Some(key)
        && tonicized_keys(&labels, &LabelRuns::new(&labels)).last() == Some(&Some(key))
}

/// Reports whether the label, read in another key, applies its chord to the tonic of `key`.
fn applies_to(label: &Label, key: Key) -> bool {
    label.key != key && label.tonicized.is_some_and(|t| t.tonic == key.tonic)
}

/// A label kept at an address of its own, the same each time, so that two are told apart by their addresses: labels are compared
/// and held by the million in some pieces, and there are only some thousands. Each is kept for good.
#[derive(Clone, Copy, Debug)]
struct KeptLabel(&'static Label);

impl KeptLabel {
    fn new(label: Label) -> KeptLabel {
        thread_local! {
            static KEPT: RefCell<FastHashSet<&'static Label>> = RefCell::default();
        }
        KEPT.with_borrow_mut(|kept| {
            KeptLabel(kept.get(&label).copied().unwrap_or_else(|| {
                let label: &'static Label = Box::leak(Box::new(label));
                kept.insert(label);
                label
            }))
        })
    }
}

impl std::ops::Deref for KeptLabel {
    type Target = Label;

    fn deref(&self) -> &Label {
        self.0
    }
}

impl PartialEq for KeptLabel {
    fn eq(&self, other: &KeptLabel) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for KeptLabel {}

impl std::hash::Hash for KeptLabel {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.0, state);
    }
}

/// Which side of a chord is looked at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Direction {
    Before,
    After,
}

use Direction::{After, Before};

/// A run of one label on a way, seen from the moment: the hypothesis on the way at its near end, its label, and whether it
/// is too short to fill a frame.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Run {
    hypothesis: KeyHypothesisId,
    label: KeptLabel,
    is_empty: bool,
}

/// Where a way leaves a run: the frame at the run's far end, and the run that stands next, if any.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Exit {
    far: usize,
    next: Option<Run>,
}

/// What is asked of the ways on one side of a chord, whichever the label offered.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Question {
    /// The nearest frame of a label that applies its chord to the key.
    Applied(Key),
    /// The nearest place where the reading makes the expert's change of key, every chord up to there common to both keys.
    Changes(Change),
    /// The farthest place up to which the reading stays in the key of the change that it is in at the moment, with
    /// chords common to both keys: twice the frame, and one further where it stays in the key at the frame itself.
    Stays(Change),
    /// The farthest place where the chord ends: one place is kept wherever it ends, though no verdict depends on which.
    Farthest,
    /// The nearest place where the chord ends with the bass that it names the lowest note there.
    OverBass,
    /// The nearest place where the chord is a cadential six-four on that side: after the moment where it goes on to the
    /// dominant over the same bass, and an expert has the dominant, and before it where it comes from no dominant.
    SixFour,
    /// The nearest place where the chord begins as the tonic of the key, which the chord before it tonicizes.
    Entered(Key),
}

impl Question {
    /// Reports whether the question is where the chord ends, and so asked beyond `Asked::cuts` as well.
    fn is_of_end(&self) -> bool {
        !matches!(self, Question::Applied(_) | Question::Changes(_) | Question::Stays(_))
    }
}

/// Reports whether the later of two answers to the question is the better one: the nearer one, or for `Stays`
/// and `Farthest` the farther.
fn is_later_better(question: &Question, direction: Direction) -> bool {
    matches!(question, Question::Stays(_) | Question::Farthest) == (direction == After)
}

/// The best answer to a question on the ways from a run, with where the way that gives it leaves the run.
type Answer = Option<(usize, Exit)>;

/// What the ways from a run on, seen from the hypothesis at its near end, answer to each question. A chord is named as it is
/// where it ends, so on the side after it the ways that name it otherwise are told apart.
#[derive(Clone, PartialEq, Debug)]
struct Side {
    label: KeptLabel,
    is_empty: bool,
    /// Where the first way leaves the run.
    first: Exit,
    /// The answers to the questions of `Asked::questions`, in their order.
    answers: Vec<Answer>,
}

impl Side {
    /// Takes the answers of other ways where they are better: `answer(index)` is their answer to a question.
    fn improve(
        &mut self,
        (questions, direction): (&[Question], Direction),
        answer: impl Fn(usize, &Question) -> Answer,
    ) {
        for (index, (question, mine)) in questions.iter().zip(&mut self.answers).enumerate() {
            let is_later = is_later_better(question, direction);
            let theirs = answer(index, question);
            let is_better = |old: usize, new: usize| if is_later { new > old } else { new < old };
            if theirs.is_some_and(|(new, _)| mine.is_none_or(|(old, _)| is_better(old, new))) {
                *mine = theirs;
            }
        }
    }

    /// Adds the ways on which the chord ends at the frame `near` and `run` stands next, which go on from there as `beyond`
    /// says, or further than anything is asked where it is `None`.
    fn meet(
        &mut self,
        (near, run): (usize, Run),
        beyond: Option<&Side>,
        (asked, of): ((&[Question], Direction), &Asked),
    ) {
        let (label, direction, chord) = (run.label, asked.1, self.label);
        let is_over_bass = of.sounds.lowest.get(near) == Some(&Some(pitch_class(chord.bass())));
        let is_six_four = chord.inversion == 2
            && match direction {
                Before => pitch_class(label.root) != pitch_class(chord.bass()),
                After => is_over_bass && goes_to_dominant(&chord, (&label, near), of),
            };
        let exit = Exit { far: near, next: Some(run) };
        let further = |index: usize| beyond.and_then(|side| side.answers[index]).map(|(at, _)| at);
        self.improve(asked, |index, question| {
            let at = match question {
                Question::Farthest => Some(near),
                Question::OverBass => is_over_bass.then_some(near),
                Question::SixFour => is_six_four.then_some(near),
                Question::Entered(key) => {
                    let in_key = || Label::new(label.key, None, chord.chord(), chord.bass());
                    (label.tonicized == Some(*key) && is_entered(&label, &in_key(), *key)).then_some(near)
                }
                _ if run.is_empty => further(index),
                Question::Applied(key) if applies_to(&label, *key) => {
                    Some(if direction == After { near } else { near - 1 })
                }
                Question::Applied(_) => further(index),
                Question::Changes(change) => {
                    let (now, goal) = change.keys(direction);
                    let goes_on = label.key == now && change.is_common(&label);
                    if label.key == goal { Some(near) } else { further(index).filter(|_| goes_on) }
                }
                Question::Stays(change) => {
                    let (_, key) = change.keys(direction);
                    let in_key = if direction == After { 2 * near + 1 } else { 2 * near - 1 };
                    Some(match label.key == key {
                        true if change.is_common(&label) => further(index).unwrap_or(in_key),
                        true => in_key,
                        false => 2 * near,
                    })
                }
            };
            at.map(|at| (at, exit))
        });
    }
}

/// Reports whether a six-four goes on at the frame to `next`, the dominant over the same bass, where an expert has the dominant.
/// The label offered may name the chord in the key of what follows, though the hypothesis names it in another.
fn goes_to_dominant(chord: &Label, (next, frame): (&Label, usize), asked: &Asked) -> bool {
    let six_four = Label::new(next.key, next.tonicized, chord.chord(), chord.bass());
    let has_dominant = |labels: &&[Option<Label>]| {
        labels.get(frame).copied().flatten().is_some_and(|label| is_dominant_of(&label, &six_four))
    };
    is_tonic_six_four(&six_four) && is_dominant_of(next, &six_four) && asked.experts.iter().any(has_dominant)
}

/// A place where the chord of a hypothesis may end on one side, with the label it has there and the runs that may stand next,
/// those too short to fill a frame passed over: the first with each label that a verdict may ask for (`is_asked_next`).
#[derive(Clone, PartialEq, Debug)]
struct End {
    far: usize,
    label: KeptLabel,
    next: Rc<[Run]>,
}

/// Lists of runs, each kept once: in a passage where many hypotheses are held, most of them end their chords at the same places
/// before the same runs.
#[derive(Default)]
struct Lists(FastHashSet<Rc<[Run]>>);

impl Lists {
    fn once(&mut self, runs: &[Run]) -> Rc<[Run]> {
        if let Some(kept) = self.0.get(runs) {
            return kept.clone();
        }
        let kept: Rc<[Run]> = runs.into();
        self.0.insert(kept.clone());
        kept
    }
}

/// An `End` as the ways to it are found: the runs that may stand next, and the lists they were read from.
struct Ending {
    far: usize,
    label: KeptLabel,
    next: Vec<Run>,
    read: Vec<Rc<[Run]>>,
}

/// Whether a verdict may ask for a run next to a chord that ends at a frame, beside those there already.
trait IsAsked: Fn(usize, &[Run], &Run) -> bool {}
impl<F: Fn(usize, &[Run], &Run) -> bool> IsAsked for F {}

impl Ending {
    /// Returns the one of `ends` at the frame with the label, which is added where there is none.
    fn at(ends: &mut Vec<Ending>, far: usize, label: KeptLabel) -> &mut Ending {
        let found = ends.iter().position(|end| (end.far, end.label) == (far, label));
        let index = found.unwrap_or_else(|| {
            ends.push(Ending { far, label, next: Vec::new(), read: Vec::new() });
            ends.len() - 1
        });
        &mut ends[index]
    }

    /// Adds the runs of a list that a verdict may ask for. A list read already adds nothing again, since a run that wasn't
    /// asked for beside fewer runs isn't beside more.
    fn read(&mut self, runs: &Rc<[Run]>, is_asked: impl IsAsked) {
        if !self.read.iter().any(|other| Rc::ptr_eq(other, runs)) {
            self.read.push(runs.clone());
            self.add(runs, is_asked);
        }
    }

    /// Adds the runs that a verdict may ask for, the first with each label.
    fn add(&mut self, runs: &[Run], is_asked: impl IsAsked) {
        for run in runs {
            let is_new = !self.next.iter().any(|other| other.label == run.label);
            if is_new && is_asked(self.far, &self.next, run) {
                self.next.push(*run);
            }
        }
    }
}

/// A relation of a label to those around it that makes a verdict better, with the index of what it is a relation to: the
/// frame where a six-four resolves, or the place of the label, key or change of an expert in `Asked`. Whether a brief chord
/// lies inside an expert's depends on its frames as well.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Relation {
    SixFour(usize),
    Brief(usize, (usize, usize)),
    Entered(usize),
    AppliedBefore(usize),
    AppliedAfter(usize),
    ChangedAfter(usize),
    ChangedBefore(usize),
}

/// Which way to follow from a run, where there are several: the first, the way that answers the question at an index best, or
/// one on which the run ends at a frame.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Toward {
    Any,
    Answer(usize),
    End(usize),
}

/// A way on one side of the moment: where it leaves the chord of the moment, and which way to follow from there.
type Way = (Exit, Toward);

/// The hypotheses next to one on ways to it or from it, each with whether the chord goes on there.
type Neighbours = Rc<[(KeyHypothesisId, bool)]>;

/// What was found on one side of the hypotheses met.
#[derive(Default)]
struct Found {
    questions: Rc<[Question]>,
    /// The frame beyond which nothing is asked.
    limit: usize,
    /// The first frame of the moment from which this was begun.
    since: usize,
    /// Whether the music heard was the whole piece.
    is_over: bool,
    neighbours: FastHashMap<KeyHypothesisId, Neighbours>,
    sides: FastHashMap<KeyHypothesisId, Rc<[Side]>>,
    ends: FastHashMap<KeyHypothesisId, Rc<[End]>>,
    /// The runs that may stand next to the places in `ends`.
    next: Lists,
    /// The one of `Asked::cuts` that `ends` holds for.
    cut: usize,
}

/// What was found of the ways of a piece from one judging point, kept from each moment for those after it, which mostly
/// ask the same of the same hypotheses.
#[derive(Default)]
pub struct Kept {
    /// Before and after the moment.
    found: [Found; 2],
    /// The chord and the label of the segment that each hypothesis met ends in.
    segments: FastHashMap<KeyHypothesisId, (Chord, KeptLabel)>,
    /// In how many frames before each frame of the piece each pitch class sounds.
    sounded: Vec<[u32; 12]>,
}

/// For how many times the reach of the verdicts what is found is kept.
const KEPT_REACHES: usize = 2;

impl Kept {
    /// Drops what doesn't serve the moment that asks `asked`.
    fn serve(&mut self, asked: &Asked, is_over: bool) {
        if self.sounded.is_empty() {
            self.sounded = vec![[0; 12]];
            for sounding in &asked.sounds.sounding {
                let before = self.sounded[self.sounded.len() - 1];
                self.sounded.push(std::array::from_fn(|pc| before[pc] + u32::from(sounding >> pc & 1)));
            }
        }
        let (start, end) = asked.moment;
        for direction in [Before, After] {
            let questions = &asked.questions[direction as usize];
            let kept = &mut self.found[direction as usize];
            let is_kept = kept.questions == *questions
                && start >= kept.since
                && match direction {
                    Before => start <= kept.since + KEPT_REACHES * asked.reach,
                    // What follows a hypothesis by the judging point is the same at each moment only at the end.
                    After => kept.is_over && is_over && end + asked.reach <= kept.limit,
                };
            if !is_kept {
                let further = if is_over { (1 + KEPT_REACHES) * asked.reach } else { asked.reach };
                let limit =
                    if direction == After { end + further } else { start.saturating_sub(asked.reach) };
                let questions = questions.clone();
                *kept = Found { questions, limit, since: start, is_over, ..Found::default() };
                self.segments.clear();
            }
            let kept = &mut self.found[direction as usize];
            if kept.cut != asked.cuts[direction as usize] {
                kept.cut = asked.cuts[direction as usize];
                kept.ends.clear();
                kept.next = Lists::default();
            }
        }
    }
}

/// The ways to and from the hypotheses held at one moment, up to one judging point.
pub struct Ways<'a> {
    heard: Heard<'a>,
    futures: &'a Futures,
    /// The first frame of each slice, and past the last.
    first_frames: &'a [usize],
    asked: Asked<'a>,
    kept: &'a mut Kept,
    /// What `follow` returned, before and after the moment.
    stretches: [FastHashMap<Way, Stretch>; 2],
}

impl<'a> Ways<'a> {
    /// `kept` is what was kept from the moments before, judged from the same point of the same piece.
    pub fn new(
        heard: Heard<'a>,
        futures: &'a Futures,
        first_frames: &'a [usize],
        (asked, kept): (Asked<'a>, &'a mut Kept),
    ) -> Self {
        kept.serve(&asked, heard.is_over());
        Ways { heard, futures, first_frames, asked, kept, stretches: Default::default() }
    }

    /// Returns the readings of the piece within which `label` is judged where it is offered from each of `givers`,
    /// hypotheses held at the moment's slice, with `label` over the chord of the moment: on the ways where the giver
    /// names the chord so, or on every way where it names it so on none, as with an answer to an open question.
    /// Neither they nor their order depend on the order of `givers`.
    pub fn paths(&mut self, givers: &[KeyHypothesisId], label: Label) -> Vec<Path> {
        let kept = KeptLabel::new(label);
        let mut givers = givers.to_vec();
        givers.sort_unstable_by_key(|giver| giver.0);
        givers.dedup();
        // Where every expert who labels the moment gives the label itself, no reading of the piece makes the verdict better.
        givers.truncate(if self.asked.labels == [label] { 1 } else { givers.len() });
        // The best ways for each relation, and those for each extent of the chord.
        let mut related: Vec<(Relation, usize, [Way; 2])> = Vec::new();
        let mut lasting: Vec<(Extent, [Way; 2])> = Vec::new();
        let mut extents: FastHashSet<(usize, usize)> = FastHashSet::default();
        for giver in givers {
            let ends = [Before, After].map(|direction| self.ends_as(giver, kept, direction));
            self.relations(giver, kept, [&ends[0], &ends[1]], &mut |relation, distance, ways| match related
                .iter_mut()
                .find(|(other, _, _)| *other == relation)
            {
                Some(best) if distance < best.1 => *best = (relation, distance, ways),
                Some(_) => {}
                None => related.push((relation, distance, ways)),
            });
            let [starts, stops] = [Before, After]
                .map(|direction| self.lasts(giver, kept, (&ends[direction as usize], direction)));
            for &(start, before) in &starts {
                for &(stop, after) in &stops {
                    if extents.insert((start, stop)) {
                        let extent = self.asked.extent(label, (start, stop), &self.kept.sounded);
                        if !lasting.iter().any(|(other, _)| *other == extent) {
                            lasting.push((extent, [before, after]));
                        }
                    }
                }
            }
        }
        let ways = lasting.into_iter().map(|(_, ways)| ways);
        let ways = ways.chain(related.into_iter().map(|(_, _, ways)| ways));
        let mut met: FastHashSet<Path> = FastHashSet::default();
        let mut paths: Vec<Path> = Vec::new();
        for [before, after] in ways {
            let chord = [(before.0.far, after.0.far, label)].into();
            let path = Path::new(self.follow(before, Before), chord, self.follow(after, After));
            if met.insert(path.clone()) {
                paths.push(path);
            }
        }
        paths
    }

    /// Returns the places where the chord that `giver` holds at the moment may end on one side: after the moment only those of
    /// the ways on which it is named as `label`, where it is so named on some.
    fn ends_as(&mut self, giver: KeyHypothesisId, label: KeptLabel, direction: Direction) -> Vec<End> {
        let mut ends = self.ends(giver, self.heard.now(), direction).to_vec();
        if direction == After && ends.iter().any(|end| end.label == label) {
            ends.retain(|end| end.label == label);
        }
        // Which runs are asked for was judged by the giver's own chord (`is_asked_next`). The label is mostly the same chord,
        // or the other chord of a dominant whose root is silent.
        let (chord, named) = self.segment(giver);
        let is_tonic = self.asked.keys.iter().any(|key| key.tonic == label.root);
        let is_asked = is_dominant_pair(&named, &label) && !is_tonic_six_four(&label) && !is_tonic;
        if chord != label.chord() && !is_asked {
            for end in &mut ends {
                let mut met: Vec<KeptLabel> = Vec::new();
                let mut next = self.runs_next((giver, direction), end, &|_| true);
                next.retain(|run| {
                    !met.contains(&run.label) && {
                        met.push(run.label);
                        true
                    }
                });
                end.next = next.into();
            }
        }
        ends
    }

    /// Returns where a run of `label` over the chord of the moment may end on one side, with the way there: at each of its
    /// `ends`, unless every way goes on with the same label there, and where a run of the same label next to it does.
    fn lasts(
        &mut self,
        giver: KeyHypothesisId,
        label: KeptLabel,
        (ends, direction): (&[End], Direction),
    ) -> Vec<(usize, Way)> {
        let mut lasts: Vec<(usize, Way)> = Vec::new();
        for end in ends {
            let other = end.next.iter().find(|run| run.label != label);
            if other.is_some() || end.next.is_empty() {
                lasts.push((end.far, (Exit { far: end.far, next: other.copied() }, Toward::Any)));
            }
            if !end.next.iter().any(|run| run.label == label) || self.asked.is_beyond(end.far, direction) {
                continue;
            }
            for run in self.runs_next((giver, direction), end, &|run| run.label == label) {
                let at = self.heard.slice_of(run.hypothesis);
                for further in self.ends(run.hypothesis, at, direction).iter().filter(|e| e.label == label) {
                    let far = further.far;
                    if !lasts.iter().any(|(other, _)| *other == far) {
                        lasts.push((far, (Exit { far: end.far, next: Some(run) }, Toward::End(far))));
                    }
                }
            }
        }
        lasts
    }

    /// Calls `add` with each relation that a verdict on `label` may count which holds on some way of `giver` on both sides of
    /// the chord, with how near it comes, less being better, and the ways. `before` and `after` are the places where the
    /// chord may end on each side.
    fn relations(
        &mut self,
        giver: KeyHypothesisId,
        label: KeptLabel,
        [before, after]: [&[End]; 2],
        add: &mut dyn FnMut(Relation, usize, [Way; 2]),
    ) {
        let now = self.heard.now();
        let sides = [Before, After].map(|direction| self.sides(giver, now, direction));
        let asked = &self.asked;
        let (start, end) = asked.moment;
        let to = |end: &End, next: Option<&Run>| (Exit { far: end.far, next: next.copied() }, Toward::Any);
        let any = |ends: &[End]| ends.first().map(|end| to(end, end.next.first()));
        let (Some(any_before), Some(any_after)) = (any(before), any(after)) else { return };
        // A cadential six-four that comes after no chord on the dominant, asked of the frame where it resolves.
        if is_tonic_six_four(&label) {
            let is_on_dominant = |before: &Label| pitch_class(before.root) == pitch_class(label.bass());
            let approach = before.iter().find_map(|end| {
                let next = end.next.iter().find(|next| !is_on_dominant(&next.label));
                (next.is_some() || end.next.is_empty()).then(|| to(end, next))
            });
            for end in after {
                let resolution = end.next.iter().find(|next| is_dominant_of(&next.label, &label));
                if let Some((approach, resolution)) = approach.zip(resolution) {
                    add(Relation::SixFour(end.far), 0, [approach, to(end, Some(resolution))]);
                }
            }
        }
        // A brief chord inside the expert's, which is the one on either side of it.
        for (b, a) in before.iter().flat_map(|b| after.iter().map(move |a| (b, a))) {
            if a.far - b.far > asked.brief {
                continue;
            }
            let sounding = &asked.sounds.sounding[b.far..a.far];
            for (index, expert) in asked.labels.iter().enumerate() {
                let states = |around: &Label| {
                    is_same_but_inversion(around, expert) && is_supported(&label, around, sounding)
                };
                let around = b.next.iter().filter(|before| states(&before.label));
                let mut around = around.flat_map(|x| a.next.iter().map(move |y| (x, y)));
                if let Some((x, y)) = around.find(|(x, y)| is_embellishing(&label, &x.label, &y.label)) {
                    add(Relation::Brief(index, (b.far, a.far)), 0, [to(b, Some(x)), to(a, Some(y))]);
                }
            }
        }
        // The way of the best answer to one of the questions of a side.
        let is_named = sides[1].iter().any(|side| side.label == label);
        let best = |direction: Direction, index: usize| {
            let is_counted = |side: &&Side| direction == Before || !is_named || side.label == label;
            let answers = sides[direction as usize].iter().filter(is_counted);
            let answers = answers.filter_map(|side| side.answers[index]);
            let answers = answers.map(|(at, exit)| (at, (exit, Toward::Answer(index))));
            match is_later_better(&asked.questions[direction as usize][index], direction) {
                true => answers.max_by_key(|(at, _)| *at),
                false => answers.min_by_key(|(at, _)| *at),
            }
        };
        for (index, &key) in asked.keys.iter().enumerate().filter(|(_, key)| label.key != **key) {
            // The tonic of the key that the chord before it tonicizes.
            let entered = before.iter().find_map(|end| {
                let next = end.next.iter().find(|before| is_entered(&before.label, &label, key))?;
                Some(to(end, Some(next)))
            });
            if let Some(entered) = entered {
                add(Relation::Entered(index), 0, [entered, any_after]);
            }
        }
        for (index, _) in asked.tonicized.iter().enumerate().filter(|(_, key)| label.key != **key) {
            if !asked.homes.contains(&label.key) {
                break;
            }
            // A chord nearby applied to the expert's key.
            if let Some((at, way)) = best(Before, index).filter(|(at, _)| at + asked.reach >= start) {
                add(Relation::AppliedBefore(index), start - at, [way, any_after]);
            }
            if let Some((at, way)) = best(After, index).filter(|(at, _)| *at < end + asked.reach) {
                add(Relation::AppliedAfter(index), at, [any_before, way]);
            }
        }
        let (keys, made, coming) = (asked.tonicized.len(), asked.made.len(), asked.coming.len());
        // The change of key that an expert makes before the moment, made after it.
        for (index, change) in asked.made.iter().enumerate() {
            if label.key == change.from && change.is_common(&label) {
                let stays = best(Before, keys + coming + index).filter(|(at, _)| *at < 2 * change.at);
                let changes = best(After, keys + index)
                    .filter(|&(at, _)| at <= change.at + asked.reach && at < change.end);
                if let Some(((_, stays), (at, changes))) = stays.zip(changes) {
                    add(Relation::ChangedAfter(index), at, [stays, changes]);
                }
            }
        }
        // The change of key that an expert makes after the moment, made before it.
        for (index, change) in asked.coming.iter().enumerate() {
            if label.key == change.to && change.is_common(&label) {
                let changes = best(Before, keys + index)
                    .filter(|&(at, _)| change.at <= at + asked.reach && at > change.start);
                let stays = best(After, keys + made + index).filter(|(at, _)| *at > 2 * change.at);
                if let Some(((at, changes), (_, stays))) = changes.zip(stays) {
                    add(Relation::ChangedBefore(index), end - at, [changes, stays]);
                }
            }
        }
    }

    /// Returns the runs of a way on one side of the moment's chord, in order: as far as the verdicts look, and one more.
    fn follow(&mut self, way: Way, direction: Direction) -> Stretch {
        if let Some(found) = self.stretches[direction as usize].get(&way) {
            return found.clone();
        }
        let mut runs = Vec::new();
        let (mut exit, mut toward) = way;
        while let Some(run) = exit.next {
            let near = exit.far;
            let is_last = self.asked.is_beyond(near, direction);
            exit = if is_last { self.beyond(near, direction) } else { self.exit(run, toward, direction) };
            if !run.is_empty {
                runs.push((near.min(exit.far), near.max(exit.far), *run.label));
            }
            if matches!(toward, Toward::End(_)) {
                toward = Toward::Any;
            }
        }
        if direction == Before {
            runs.reverse();
        }
        // Many ways give the same runs.
        let same = self.stretches[direction as usize].values().find(|other| other[..] == runs[..]).cloned();
        let stretch = same.unwrap_or_else(|| runs.into());
        self.stretches[direction as usize].insert(way, stretch.clone());
        stretch
    }

    /// Where a way leaves a run that begins where nothing more is asked than what label it has: after one frame.
    fn beyond(&self, near: usize, direction: Direction) -> Exit {
        Exit { far: if direction == After { near + 1 } else { near - 1 }, next: None }
    }

    /// Returns where a way leaves a run.
    fn exit(&mut self, run: Run, toward: Toward, direction: Direction) -> Exit {
        let at = self.heard.slice_of(run.hypothesis);
        if let Toward::End(far) = toward {
            let ends = self.ends(run.hypothesis, at, direction);
            let end = ends.iter().find(|end| (end.far, end.label) == (far, run.label));
            return Exit { far, next: end.and_then(|end| end.next.first().copied()) };
        }
        let sides = self.sides(run.hypothesis, at, direction);
        let side = sides.iter().find(|side| (side.label, side.is_empty) == (run.label, run.is_empty));
        let side = side.expect("a run found on a way");
        let best = match toward {
            Toward::Answer(index) => side.answers[index].map(|(_, exit)| exit),
            _ => None,
        };
        best.unwrap_or(side.first)
    }

    fn segment(&mut self, hypothesis: KeyHypothesisId) -> (Chord, KeptLabel) {
        *self.kept.segments.entry(hypothesis).or_insert_with(|| {
            let segment = self.heard.segment(hypothesis);
            (segment.heard.chord, KeptLabel::new(segment.label()))
        })
    }

    /// Returns what the ways on one side of the chord that a hypothesis holds at its own slice, `at`, answer to the
    /// questions, for each label that the chord may have on them.
    fn sides(&mut self, hypothesis: KeyHypothesisId, at: usize, direction: Direction) -> Rc<[Side]> {
        if let Some(found) = self.kept.found[direction as usize].sides.get(&hypothesis) {
            return found.clone();
        }
        let label = self.segment(hypothesis).1;
        let (near, there) = self.edge(at, direction);
        let is_short = self.first_frames[at] == self.first_frames[at + 1];
        let questions = self.kept.found[direction as usize].questions.clone();
        let asked = (&*questions, direction);
        let mut sides: Vec<Side> = Vec::new();
        let mut read: Vec<Rc<[Side]>> = Vec::new();
        for &(other, goes_on) in self.neighbours(hypothesis, direction).iter() {
            if goes_on {
                let theirs = self.sides(other, there, direction);
                // Hypotheses on one run of a chord mostly go on alike.
                if read.iter().any(|read| Rc::ptr_eq(read, &theirs)) {
                    continue;
                }
                read.push(theirs.clone());
                for side in theirs.iter() {
                    let label = if direction == After { side.label } else { label };
                    let mine =
                        side_at(&mut sides, (label, side.is_empty && is_short), side.first, &questions);
                    mine.improve(asked, |index, _| side.answers[index]);
                }
                continue;
            }
            let is_beyond = self.is_beyond_kept(near, direction);
            let beyond = if is_beyond { Rc::default() } else { self.sides(other, there, direction) };
            for (index, run) in self.runs_of(other, there, near, direction).into_iter().enumerate() {
                let exit = Exit { far: near, next: Some(run) };
                let mine = side_at(&mut sides, (label, is_short), exit, &questions);
                mine.meet((near, run), beyond.get(index), (asked, &self.asked));
            }
        }
        if sides.is_empty() {
            let far = self.outer_end(hypothesis, near, direction);
            // The last key goes on to the end of the piece.
            let stays = if direction == After { usize::MAX } else { 2 * far };
            let answer = |question: &Question| match question {
                Question::Stays(_) => Some(stays),
                Question::Farthest => Some(far),
                _ => None,
            };
            let exit = Exit { far, next: None };
            let is_empty = is_short && far == near;
            let side = side_at(&mut sides, (label, is_empty), exit, &questions);
            side.improve(asked, |_, question| answer(question).map(|at| (at, exit)));
        }
        let same = read.into_iter().find(|theirs| theirs[..] == sides[..]);
        let sides: Rc<[Side]> = same.unwrap_or_else(|| sides.into());
        self.kept.found[direction as usize].sides.insert(hypothesis, sides.clone());
        sides
    }

    /// Returns the places where the chord that a hypothesis holds at its own slice, `at`, may end on one side: every one up to
    /// the cut (`Asked::cuts`), and beyond it those that answer a question of where it ends.
    fn ends(&mut self, hypothesis: KeyHypothesisId, at: usize, direction: Direction) -> Rc<[End]> {
        if let Some(found) = self.kept.found[direction as usize].ends.get(&hypothesis) {
            return found.clone();
        }
        let (chord, label) = self.segment(hypothesis);
        let (near, there) = self.edge(at, direction);
        // Seen from here, whether a run of the chord is brief.
        let inner = if direction == After { self.first_frames[at] } else { self.first_frames[at + 1] };
        let brief = self.asked.brief;
        let cut = self.asked.cuts[direction as usize];
        let is_cut = if direction == After { inner >= cut } else { inner <= cut };
        if is_cut {
            let sides = self.sides(hypothesis, at, direction);
            let questions = self.kept.found[direction as usize].questions.clone();
            let last = |side: &Side| {
                let answers =
                    questions.iter().zip(&side.answers).filter(|(question, _)| question.is_of_end());
                let mut exits: Vec<Exit> = Vec::new();
                answers.for_each(|(_, answer)| add_new(&mut exits, answer.map(|(_, exit)| exit)));
                let label = side.label;
                exits.into_iter().map(move |exit| End {
                    far: exit.far,
                    label,
                    next: exit.next.into_iter().collect(),
                })
            };
            let ends: Rc<[End]> = sides.iter().flat_map(last).collect();
            self.kept.found[direction as usize].ends.insert(hypothesis, ends.clone());
            return ends;
        }
        let mut read: Vec<Rc<[End]>> = Vec::new();
        let mut ends: Vec<Ending> = Vec::new();
        let is_asked = |far: usize, all: &[Run], run: &Run| {
            all.len() < 2
                || far.abs_diff(inner) <= brief
                || is_asked_next((chord, label), all, run, direction)
        };
        for &(other, goes_on) in self.neighbours(hypothesis, direction).iter() {
            if goes_on {
                let theirs = self.ends(other, there, direction);
                if read.iter().any(|read| Rc::ptr_eq(read, &theirs)) {
                    continue;
                }
                read.push(theirs.clone());
                for end in theirs.iter() {
                    let label = if direction == After { end.label } else { label };
                    Ending::at(&mut ends, end.far, label).read(&end.next, is_asked);
                }
                continue;
            }
            for run in self.runs_of(other, there, near, direction) {
                if !run.is_empty {
                    Ending::at(&mut ends, near, label).add(&[run], is_asked);
                    continue;
                }
                for end in self.ends(other, there, direction).iter() {
                    if (end.far, end.label) == (near, run.label) {
                        Ending::at(&mut ends, near, label).read(&end.next, is_asked);
                    }
                }
            }
        }
        if ends.is_empty() {
            Ending::at(&mut ends, self.outer_end(hypothesis, near, direction), label);
        }
        let lists = &mut self.kept.found[direction as usize].next;
        let kept = |end: Ending| End { far: end.far, label: end.label, next: lists.once(&end.next) };
        let ends: Vec<End> = ends.into_iter().map(kept).collect();
        let same = read.into_iter().find(|theirs| theirs[..] == ends[..]);
        let ends: Rc<[End]> = same.unwrap_or_else(|| ends.into());
        self.kept.found[direction as usize].ends.insert(hypothesis, ends.clone());
        ends
    }

    /// Returns every run that `is_wanted` picks which may stand next to the chord that `giver` holds at the moment, where the
    /// chord ends as `end` says, runs too short to fill a frame passed over.
    fn runs_next(
        &mut self,
        (giver, direction): (KeyHypothesisId, Direction),
        end: &End,
        is_wanted: &dyn Fn(&Run) -> bool,
    ) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        let mut met: FastHashSet<(KeyHypothesisId, bool)> = FastHashSet::default();
        // Each hypothesis with its slice, and whether the chord has ended before it.
        let mut ahead = vec![(giver, self.heard.now(), false)];
        while let Some((hypothesis, at, has_ended)) = ahead.pop() {
            let (near, there) = self.edge(at, direction);
            let is_end = near == end.far
                && (has_ended || direction == Before || self.segment(hypothesis).1 == end.label);
            for &(other, goes_on) in self.neighbours(hypothesis, direction).iter() {
                if goes_on {
                    ahead.extend(met.insert((other, has_ended)).then_some((other, there, has_ended)));
                } else if is_end {
                    for run in self.runs_of(other, there, near, direction) {
                        if run.is_empty {
                            ahead.extend(met.insert((other, true)).then_some((other, there, true)));
                        } else if is_wanted(&run) {
                            runs.push(run);
                        }
                    }
                }
            }
        }
        runs
    }

    /// Returns the runs of the chord that a hypothesis holds at its own slice, `at`, seen from the frame `near`: one for each
    /// of its `sides`, or where nothing more is asked than its label, for each label it may have.
    fn runs_of(
        &mut self,
        hypothesis: KeyHypothesisId,
        at: usize,
        near: usize,
        direction: Direction,
    ) -> Vec<Run> {
        let run = |label: KeptLabel, is_empty: bool| Run { hypothesis, label, is_empty };
        if !self.is_beyond_kept(near, direction) {
            let sides = self.sides(hypothesis, at, direction);
            return sides.iter().map(|side| run(side.label, side.is_empty)).collect();
        }
        if direction == Before {
            return vec![run(self.segment(hypothesis).1, false)];
        }
        let mut runs: Vec<Run> = Vec::new();
        for end in self.futures.chord_ends(&self.heard, hypothesis) {
            add_new(&mut runs, Some(run(KeptLabel::new(end.label), false)));
        }
        runs
    }

    /// The frame at which the slice `at` ends on one side, and the slice next to it there.
    fn edge(&self, at: usize, direction: Direction) -> (usize, usize) {
        match direction {
            Before => (self.first_frames[at], at.wrapping_sub(1)),
            After => (self.first_frames[at + 1], at + 1),
        }
    }

    /// The frame at which the chord of a hypothesis with nothing beyond it ends: the first chord begins where its segment
    /// does.
    fn outer_end(&self, hypothesis: KeyHypothesisId, near: usize, direction: Direction) -> usize {
        match direction {
            Before => near.min(self.first_frames[self.heard.segment(hypothesis).heard.start as usize]),
            After => near,
        }
    }

    /// Reports whether what is kept answers nothing of the labels on the far side of the frame.
    fn is_beyond_kept(&self, frame: usize, direction: Direction) -> bool {
        let limit = self.kept.found[direction as usize].limit;
        if direction == Before { frame < limit } else { frame >= limit }
    }

    /// Returns the hypotheses at the slice next to a hypothesis's on ways to it or from it, each with whether the chord goes
    /// on there.
    fn neighbours(&mut self, hypothesis: KeyHypothesisId, direction: Direction) -> Neighbours {
        if let Some(found) = self.kept.found[direction as usize].neighbours.get(&hypothesis) {
            return found.clone();
        }
        let links: Vec<(KeyHypothesisId, Link)> = match direction {
            After => self.futures.next_of(hypothesis).collect(),
            Before => {
                let parent = self.heard.parent_of(hypothesis);
                let is_opened = self.heard.previous_of(hypothesis) == parent;
                let link = if is_opened { Link::Opens } else { Link::Extends };
                let pasts = self.heard.merged().pasts_of(hypothesis).map(|past| (past, Link::Merged));
                (parent != KeyHypothesisId::NONE).then_some((parent, link)).into_iter().chain(pasts).collect()
            }
        };
        let chord = self.segment(hypothesis).0;
        let goes_on = |(other, link)| match link {
            Link::Extends => (other, true),
            Link::Opens => (other, false),
            Link::Merged => (other, self.segment(other).0 == chord),
        };
        let neighbours: Neighbours = links.into_iter().map(goes_on).collect();
        self.kept.found[direction as usize].neighbours.insert(hypothesis, neighbours.clone());
        neighbours
    }
}

/// Reports whether one label may be offered in place of both: they are the same chord over the same bass, or in root position,
/// as above a pedal, or the two chords of a dominant whose root is silent.
fn is_named_alike(a: &Label, b: &Label) -> bool {
    let is_same = a.chord() == b.chord() && (a.inversion == b.inversion || a.inversion == 0);
    is_same || is_dominant_pair(a, b)
}

/// Reports whether a verdict may ask for `run` next to a chord whatever its length, besides that some label stands there:
/// a run that may be named alike; before the moment one that tonicizes the chord's root; and next to a
/// six-four a dominant that it may resolve to, or a chord before it that is no dominant, where `next` has none.
fn is_asked_next((chord, label): (Chord, KeptLabel), next: &[Run], run: &Run, direction: Direction) -> bool {
    let root = pitch_class(run.label.root);
    let is_off_dominant = |run: &Run| pitch_class(run.label.root) != pitch_class(label.bass());
    is_named_alike(&run.label, &label)
        || match direction {
            Before => {
                run.label.tonicized.is_some_and(|key| pitch_class(key.tonic) == pitch_class(chord.root))
                    || label.inversion == 2 && is_off_dominant(run) && !next.iter().any(is_off_dominant)
            }
            After => label.inversion == 2 && run.label.inversion == 0 && root == pitch_class(label.bass()),
        }
}

/// Returns the one of `sides` with the label, empty or not, which is added, with no answers, where there is none.
fn side_at<'s>(
    sides: &'s mut Vec<Side>,
    (label, is_empty): (KeptLabel, bool),
    first: Exit,
    questions: &[Question],
) -> &'s mut Side {
    let found = sides.iter().position(|side| (side.label, side.is_empty) == (label, is_empty));
    let index = found.unwrap_or_else(|| {
        sides.push(Side { label, is_empty, first, answers: vec![None; questions.len()] });
        sides.len() - 1
    });
    &mut sides[index]
}
