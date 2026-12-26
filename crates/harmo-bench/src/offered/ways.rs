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
use harmo::offers::offer::pool::futures::Futures;
use harmo::pitch::pitch_class;
use harmo::readers::tonicization::tonicized_keys::tonicized_keys;
use harmo::score::frames::LabelRuns;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::{is_same_but_inversion, is_tonic_six_four};
use harmo::theory::pivot::can_pivot;
use places::{Building, ListOf, Places, Sides};
use std::cell::RefCell;
use std::rc::Rc;

mod places;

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
struct KeptLabel(&'static Named);

#[derive(Debug)]
struct Named {
    label: Label,
    /// How many labels were kept before this one.
    number: u32,
}

impl KeptLabel {
    fn new(label: Label) -> KeptLabel {
        thread_local! {
            static KEPT: RefCell<FastHashMap<Label, KeptLabel>> = RefCell::default();
        }
        KEPT.with_borrow_mut(|kept| {
            let number = kept.len() as u32;
            *kept.entry(label).or_insert_with(|| KeptLabel(Box::leak(Box::new(Named { label, number }))))
        })
    }
}

impl std::ops::Deref for KeptLabel {
    type Target = Label;

    fn deref(&self) -> &Label {
        &self.0.label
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
        self.0.number.hash(state);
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
#[derive(Clone, Copy, Debug)]
struct Side {
    label: KeptLabel,
    is_empty: bool,
    /// Where the first way leaves the run.
    first: Exit,
    /// Where the answers to the questions of `Asked::questions` are kept (`SidesOf::answers`).
    answers: usize,
}

/// A side as it is found, with its answers to the questions, in their order.
struct SideFound<'s> {
    label: KeptLabel,
    answers: &'s mut [Answer],
}

impl SideFound<'_> {
    /// Takes the answers of other ways where they are better: `answer(index)` is their answer to a question.
    fn improve(
        &mut self,
        (questions, direction): (&[Question], Direction),
        answer: impl Fn(usize, &Question) -> Answer,
    ) {
        for (index, (question, mine)) in questions.iter().zip(self.answers.iter_mut()).enumerate() {
            let is_later = is_later_better(question, direction);
            let theirs = answer(index, question);
            let is_better = |old: usize, new: usize| if is_later { new > old } else { new < old };
            if theirs.is_some_and(|(new, _)| mine.is_none_or(|(old, _)| is_better(old, new))) {
                *mine = theirs;
            }
        }
    }

    /// Adds what the ways on which the chord ends at the frame `near` and `run` stands next answer to the questions of where
    /// the chord ends.
    fn end(&mut self, (near, run): (usize, Run), (asked, of): ((&[Question], Direction), &Asked)) {
        let exit = Exit { far: near, next: Some(run) };
        let chord = self.label;
        self.improve(asked, |_, question| {
            answers_end(question, chord, (near, run.label), (asked.1, of)).then_some((near, exit))
        });
    }
}

/// Reports whether a chord that ends at the frame `near`, where a run of `label` stands next, answers a question of where it
/// ends.
fn answers_end(
    question: &Question,
    chord: KeptLabel,
    (near, label): (usize, KeptLabel),
    (direction, of): (Direction, &Asked),
) -> bool {
    let is_over_bass = || of.sounds.lowest.get(near) == Some(&Some(pitch_class(chord.bass())));
    match question {
        Question::Farthest => true,
        Question::OverBass => is_over_bass(),
        Question::SixFour => {
            chord.inversion == 2
                && match direction {
                    Before => pitch_class(label.root) != pitch_class(chord.bass()),
                    After => is_over_bass() && goes_to_dominant(&chord, (&label, near), of),
                }
        }
        Question::Entered(key) => {
            let in_key = || Label::new(label.key, None, chord.chord(), chord.bass());
            label.tonicized == Some(*key) && is_entered(&label, &in_key(), *key)
        }
        Question::Applied(_) | Question::Changes(_) | Question::Stays(_) => false,
    }
}

/// Returns what the ways on which a run of the label stands next to a chord that ends at the frame `near` answer to a question
/// that isn't of where the chord ends, whatever that chord is. `further` is what they answer from the run on, or `None`
/// where that is further than anything is asked.
fn answer_past(
    question: &Question,
    (near, label, is_empty): (usize, &Label, bool),
    direction: Direction,
    further: Option<usize>,
) -> Option<usize> {
    match question {
        _ if question.is_of_end() => None,
        _ if is_empty => further,
        Question::Applied(key) if applies_to(label, *key) => {
            Some(if direction == After { near } else { near - 1 })
        }
        Question::Changes(change) => {
            let (now, goal) = change.keys(direction);
            let goes_on = || label.key == now && change.is_common(label);
            if label.key == goal { Some(near) } else { further.filter(|_| goes_on()) }
        }
        Question::Stays(change) => {
            let (_, key) = change.keys(direction);
            let in_key = if direction == After { 2 * near + 1 } else { 2 * near - 1 };
            Some(match label.key == key {
                true if change.is_common(label) => further.unwrap_or(in_key),
                true => in_key,
                false => 2 * near,
            })
        }
        _ => further,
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
    /// The place of those runs in `Lists`.
    list: u32,
}

/// Lists of runs, each kept once: in a passage where many hypotheses are held, most of them end their chords at the same places
/// before the same runs.
#[derive(Default)]
struct Lists {
    /// The lists, each with the number of its labels.
    all: Vec<(Rc<[Run]>, u32)>,
    places: FastHashMap<Rc<[Run]>, u32>,
    /// The number of the labels of each list, in their order.
    names: FastHashMap<Box<[u32]>, u32>,
    /// The place of the runs of a list that may be asked for next to a chord with a label, by whether the chord is brief, by the
    /// place of the list and the number of the label.
    asked: FastHashMap<(u32, u32, bool), u32>,
    /// The place of the runs that may be asked for of those that open after a chord with a label, by the place of the list of
    /// hypotheses that open them (`Futures::opens`) and the number of the label.
    opened: FastHashMap<(u32, u32), u32>,
}

impl Lists {
    /// Keeps a list, once, and returns its place.
    fn place(&mut self, runs: &[Run]) -> u32 {
        if let Some(&place) = self.places.get(runs) {
            return place;
        }
        let labels: Box<[u32]> = runs.iter().map(|run| run.label.0.number).collect();
        let count = self.names.len() as u32;
        let names = *self.names.entry(labels).or_insert(count);
        let kept: Rc<[Run]> = runs.into();
        let place = self.all.len() as u32;
        self.all.push((kept.clone(), names));
        self.places.insert(kept, place);
        place
    }

    /// Returns the end of a chord next to the runs at a place.
    fn end(&self, (far, label): (usize, KeptLabel), list: u32) -> End {
        End { far, label, next: self.all[list as usize].0.clone(), list }
    }
}

/// An `End` as the ways to it are found: the runs that may stand next, the labels tried so far, and the numbers of the labels
/// of the lists read.
struct Ending {
    far: usize,
    label: KeptLabel,
    next: Vec<Run>,
    tried: Vec<KeptLabel>,
    read: Vec<u32>,
}

/// Whether a verdict may ask for a run next to a chord that ends at a frame, beside those there already.
trait IsAsked: Fn(usize, &[Run], &Run) -> bool {}
impl<F: Fn(usize, &[Run], &Run) -> bool> IsAsked for F {}

impl Ending {
    fn new(far: usize, label: KeptLabel) -> Ending {
        Ending { far, label, next: Vec::new(), tried: Vec::new(), read: Vec::new() }
    }

    /// Returns the one of `ends` at the frame with the label, which is added where there is none.
    fn at(ends: &mut Vec<Ending>, far: usize, label: KeptLabel) -> &mut Ending {
        let found = ends.iter().position(|end| (end.far, end.label) == (far, label));
        let index = found.unwrap_or_else(|| {
            ends.push(Ending::new(far, label));
            ends.len() - 1
        });
        &mut ends[index]
    }

    /// Adds the runs next to another end that a verdict may ask for. Runs with the same labels as those of an end read already
    /// add nothing.
    fn read(&mut self, (runs, names): (&[Run], u32), is_asked: impl IsAsked) {
        if !self.read.contains(&names) {
            self.read.push(names);
            self.add(runs, is_asked);
        }
    }

    /// Adds the runs that a verdict may ask for, the first with each label. A run that wasn't asked for beside fewer runs isn't
    /// beside more.
    fn add(&mut self, runs: &[Run], is_asked: impl IsAsked) {
        for run in runs {
            if !self.tried.contains(&run.label) {
                self.tried.push(run.label);
                if is_asked(self.far, &self.next, run) {
                    self.next.push(*run);
                }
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

/// What the hypotheses that open a new chord after others tell of the ways on, for all the hypotheses that they open after.
struct Opened {
    /// The first run that opens.
    first: Exit,
    /// The first run with each label.
    runs: Vec<Run>,
    /// The best answers to the questions that aren't of where the chord before ends, each with the hypothesis that opens on
    /// the way that gives it.
    answers: Vec<Option<(usize, Exit, KeyHypothesisId)>>,
}

/// A `Side` as the ways on are found, read from the hypotheses that follow in the order in which they are listed: with the
/// hypothesis that gives its first way and the place of that way there, and the hypothesis that gives each answer. Of equal
/// answers the one read first is kept: that of the hypothesis stored last.
struct Met {
    side: Side,
    first: (std::cmp::Reverse<u32>, usize),
}

/// Takes the answer of another hypothesis to a question after the moment where it is better.
fn improve_by(
    question: &Question,
    (mine, by): (&mut Answer, &mut u32),
    (at, exit): (usize, Exit),
    other: u32,
) {
    let is_later = is_later_better(question, After);
    let is_better = mine.is_none_or(|(old, _)| if old == at { other > *by } else { (at > old) == is_later });
    if is_better {
        (*mine, *by) = (Some((at, exit)), other);
    }
}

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
    sides: Sides,
    /// What was found of each list of hypotheses that open after others, by its place (`Futures::opens`).
    opened: FastHashMap<u32, Rc<Opened>>,
    ends: ListOf<End>,
    /// The hypothesis at which the chord of each goes on (`Ways::step`).
    steps: Places,
    /// The runs next to hypotheses (`Ways::beside`, `Ways::labels_beside`), by the hypothesis before the moment, and after it by
    /// the place of the list of those that open there.
    beside: FastHashMap<u32, (Rc<[Run]>, bool)>,
    labels_beside: FastHashMap<u32, Rc<[Run]>>,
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
    /// Room to find sides in (`Ways::sides_after`).
    met: Vec<Met>,
    by: Vec<u32>,
    /// The labels of the piece's hypotheses, by their places in `Links`.
    labels: Vec<KeptLabel>,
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
                let found = std::mem::take(kept);
                let questions = questions.clone();
                let (sides, ends, steps) =
                    (found.sides.cleared(), found.ends.cleared(), found.steps.cleared());
                *kept =
                    Found { questions, limit, since: start, is_over, sides, ends, steps, ..Found::default() };
            }
            let kept = &mut self.found[direction as usize];
            if kept.cut != asked.cuts[direction as usize] {
                kept.cut = asked.cuts[direction as usize];
                kept.ends = std::mem::take(&mut kept.ends).cleared();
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
    /// What `ends_beside_all` returned, before and after the moment.
    beside_all: [FastHashMap<KeyHypothesisId, Rc<[End]>>; 2],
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
        let links = futures.links();
        let labels = (kept.labels.len()..links.count_named()).map(|place| *links.named(place as u32));
        kept.labels.extend(labels.map(KeptLabel::new));
        Ways {
            heard,
            futures,
            first_frames,
            asked,
            kept,
            stretches: Default::default(),
            beside_all: Default::default(),
        }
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
    fn ends_as(&mut self, giver: KeyHypothesisId, label: KeptLabel, direction: Direction) -> Rc<[End]> {
        // Which runs are asked for was judged by the giver's own chord (`is_asked_next`). The label is mostly the same chord,
        // or the other chord of a dominant whose root is silent.
        let named = self.label(giver);
        let is_tonic = self.asked.keys.iter().any(|key| key.tonic == label.root);
        let is_asked = is_dominant_pair(&named, &label) && !is_tonic_six_four(&label) && !is_tonic;
        if named.chord() != label.chord() && !is_asked {
            // The giver names none of its ends as another chord.
            return self.ends_beside_all(giver, direction);
        }
        let ends = self.ends(giver, self.heard.now(), direction);
        let is_named = |end: &&End| end.label == label;
        match direction == After
            && ends.iter().any(|end| end.label == label)
            && !ends.iter().all(|end| is_named(&end))
        {
            true => ends.iter().filter(is_named).cloned().collect(),
            false => ends,
        }
    }

    /// Returns the places where the chord that `giver` holds at the moment may end on one side, each with the first run of every
    /// label that may stand next to it, whether or not a verdict on the giver's own label may ask for it.
    fn ends_beside_all(&mut self, giver: KeyHypothesisId, direction: Direction) -> Rc<[End]> {
        if let Some(found) = self.beside_all[direction as usize].get(&giver) {
            return found.clone();
        }
        let mut ends = self.ends(giver, self.heard.now(), direction).to_vec();
        for end in &mut ends {
            let places = self.places_next((giver, direction), end);
            end.next = match places[..] {
                [place] => self.labels_beside(place, direction),
                _ => {
                    let runs = places.into_iter().map(|place| self.labels_beside(place, direction));
                    first_of_each_label(&runs.collect::<Vec<_>>().concat())
                }
            };
        }
        let ends: Rc<[End]> = ends.into();
        self.beside_all[direction as usize].insert(giver, ends.clone());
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
            let places = self.places_next((giver, direction), end).into_iter();
            let next: Vec<Run> = places
                .flat_map(|place| {
                    let (runs, _) = self.beside(place, direction);
                    let runs = runs.iter().copied().filter(|run| run.label == label && !run.is_empty);
                    runs.collect::<Vec<_>>()
                })
                .collect();
            for run in next {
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
        let places = [Before, After].map(|direction| self.sides_place(giver, now, direction));
        let sides = [Before, After].map(|d| self.kept.found[d as usize].sides.list(places[d as usize]));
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
        let is_named = sides[1].sides.iter().any(|side| side.label == label);
        let best = |direction: Direction, index: usize| {
            let is_counted = |side: &&Side| direction == Before || !is_named || side.label == label;
            let list = sides[direction as usize];
            let answers = list.sides.iter().filter(is_counted);
            let answers = answers.filter_map(|side| list.answers(side)[index]);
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
        let place = self.sides_place(run.hypothesis, at, direction);
        let list = self.kept.found[direction as usize].sides.list(place);
        let side = list.sides.iter().find(|side| (side.label, side.is_empty) == (run.label, run.is_empty));
        let side = side.expect("a run found on a way");
        let best = match toward {
            Toward::Answer(index) => list.answers(side)[index].map(|(_, exit)| exit),
            _ => None,
        };
        best.unwrap_or(side.first)
    }

    /// The label of the segment that a hypothesis ends in.
    fn label(&self, hypothesis: KeyHypothesisId) -> KeptLabel {
        self.kept.labels[self.futures.links().label_of(hypothesis) as usize]
    }

    /// Finds what the ways on one side of the chord that a hypothesis holds at its own slice, `at`, answer to the questions,
    /// for each label that the chord may have on them (`Side`), and returns the place of the list (`Sides::list`).
    fn sides_place(&mut self, hypothesis: KeyHypothesisId, at: usize, direction: Direction) -> u32 {
        if let Some(found) = self.kept.found[direction as usize].sides.of.get(hypothesis) {
            return found;
        }
        let label = self.label(hypothesis);
        let (near, there) = self.edge(at, direction);
        let is_short = self.first_frames[at] == self.first_frames[at + 1];
        let questions = self.kept.found[direction as usize].questions.clone();
        let asked = (&*questions, direction);
        let (mut sides, read) = match direction {
            Before => self.sides_before(hypothesis, (near, there), is_short),
            After => self.sides_after(hypothesis, (near, there), is_short),
        };
        if sides.sides.is_empty() {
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
            let mut side = sides.at((label, is_empty), exit);
            side.improve(asked, |_, question| answer(question).map(|at| (at, exit)));
        }
        let kept = &mut self.kept.found[direction as usize].sides;
        let same = read.into_iter().find(|&theirs| kept.list(theirs).is_alike(&sides));
        let place = same.unwrap_or_else(|| kept.keep(&sides));
        kept.building = sides;
        kept.of.set(hypothesis, place);
        place
    }

    /// Returns what the ways to the chord that a hypothesis holds answer, for each label it may have, and the places of the
    /// lists of sides read where the chord goes on.
    fn sides_before(
        &mut self,
        hypothesis: KeyHypothesisId,
        (near, there): (usize, usize),
        is_short: bool,
    ) -> (Building, Vec<u32>) {
        let (label, direction) = (self.label(hypothesis), Before);
        let is_beyond = self.is_beyond_kept(near, direction);
        let (heard, futures) = (self.heard, self.futures);
        let neighbours = || futures.links().before(&heard, hypothesis);
        for (other, goes_on) in neighbours() {
            if goes_on || !is_beyond {
                self.sides_place(other, there, direction);
            }
        }
        let questions = self.kept.found[direction as usize].questions.clone();
        let asked = (&*questions, direction);
        let mut sides = self.kept.found[direction as usize].sides.building(questions.len());
        let mut read: Vec<u32> = Vec::new();
        self.kept.found[direction as usize].sides.reader += 1;
        for (other, goes_on) in neighbours() {
            if !goes_on && is_beyond {
                for beyond in self.labels_beyond(other, direction) {
                    // Only the label is asked for, so a run of a label met already tells nothing new.
                    if self.kept.found[direction as usize].sides.is_new_label(beyond) {
                        let run = Run { hypothesis: other, label: beyond, is_empty: false };
                        let exit = Exit { far: near, next: Some(run) };
                        let mut mine = sides.at((label, is_short), exit);
                        mine.end((near, run), (asked, &self.asked));
                        let past = |question: &Question| {
                            answer_past(question, (near, &beyond, false), direction, None)
                        };
                        mine.improve(asked, |_, question| past(question).map(|at| (at, exit)));
                    }
                }
                continue;
            }
            // Sides that answer alike have nothing better to add than the first of them read.
            let kept = &mut self.kept.found[direction as usize].sides;
            let Some(place) = kept.read(other, goes_on) else { continue };
            if goes_on {
                read.push(place);
                let theirs = kept.list(place);
                for side in theirs.sides {
                    let mut mine = sides.at((label, side.is_empty && is_short), side.first);
                    mine.improve(asked, |index, _| theirs.answers(side)[index]);
                }
                continue;
            }
            let past = kept.past(place, near, asked);
            for (index, &past) in past.iter().enumerate() {
                let Side { label: theirs, is_empty, .. } = kept.list(place).sides[index];
                let run = Run { hypothesis: other, label: theirs, is_empty };
                let exit = Exit { far: near, next: Some(run) };
                let mut mine = sides.at((label, is_short), exit);
                if kept.is_new_label(theirs) {
                    mine.end((near, run), (asked, &self.asked));
                }
                if let Some(answers) = kept.read_past(past) {
                    mine.improve(asked, |index, _| answers[index].map(|at| (at, exit)));
                }
            }
        }
        (sides, read)
    }

    /// Returns what the ways on from the chord that a hypothesis holds answer, for each label it may have where it ends, and
    /// the places of the lists of sides read where the chord goes on.
    fn sides_after(
        &mut self,
        hypothesis: KeyHypothesisId,
        (near, there): (usize, usize),
        is_short: bool,
    ) -> (Building, Vec<u32>) {
        let (label, futures) = (self.label(hypothesis), self.futures);
        for other in futures.goes_on(hypothesis) {
            self.sides_place(other, there, After);
        }
        let opened = futures.opens(hypothesis).map(|(list, opens)| (self.opened(list, (near, there)), opens));
        let questions = self.kept.found[After as usize].questions.clone();
        let mut sides = self.kept.found[After as usize].sides.building(questions.len());
        let mut met = std::mem::take(&mut self.kept.met);
        // The hypothesis that gives each of the answers.
        let mut by = std::mem::take(&mut self.kept.by);
        met.clear();
        by.clear();
        if let Some((opened, opens)) = opened {
            let next = |run: &Run| Exit { far: near, next: Some(*run) };
            let of = (After, &self.asked);
            let answers = questions.iter().zip(&opened.answers).map(|(question, answer)| match question {
                // The other questions of where the chord ends ask nothing of the chord that opens.
                Question::SixFour if label.inversion == 2 => {
                    let mut runs = opened.runs.iter();
                    let run = runs.find(|run| answers_end(question, label, (near, run.label), of));
                    run.map(|run| (near, next(run), run.hypothesis))
                }
                _ if question.is_of_end() => {
                    let run = opened.first.next.expect("a run that opens");
                    let is_answer = answers_end(question, label, (near, run.label), of);
                    is_answer.then_some((near, opened.first, opens))
                }
                _ => *answer,
            });
            for answer in answers {
                sides.answers.push(answer.map(|(at, exit, _)| (at, exit)));
                by.push(answer.map_or(0, |(_, _, by)| by.0));
            }
            let side = Side { label, is_empty: is_short, first: opened.first, answers: 0 };
            met.push(Met { side, first: (std::cmp::Reverse(opens.0), 0) });
        }
        let mut read: Vec<u32> = Vec::new();
        for other in futures.goes_on(hypothesis) {
            let kept = &self.kept.found[After as usize].sides;
            let place = kept.of.get(other).expect("found above");
            read.push(place);
            let theirs = kept.list(place);
            for (index, side) in theirs.sides.iter().enumerate() {
                let first = (std::cmp::Reverse(other.0), index);
                let alike = (side.label, side.is_empty && is_short);
                let mine = met.iter().position(|met| (met.side.label, met.side.is_empty) == alike);
                let mine = mine.unwrap_or_else(|| {
                    let answers = sides.answers.len();
                    sides.answers.resize(answers + questions.len(), None);
                    by.resize(answers + questions.len(), 0);
                    let side = Side { label: alike.0, is_empty: alike.1, first: side.first, answers };
                    met.push(Met { side, first });
                    met.len() - 1
                });
                let mine = &mut met[mine];
                if first < mine.first {
                    (mine.first, mine.side.first) = (first, side.first);
                }
                let (answers, by) = (&mut sides.answers[mine.side.answers..], &mut by[mine.side.answers..]);
                let mine = answers.iter_mut().zip(by);
                for ((question, mine), answer) in questions.iter().zip(mine).zip(theirs.answers(side)) {
                    if let Some(answer) = answer {
                        improve_by(question, mine, *answer, other.0);
                    }
                }
            }
        }
        met.sort_by_key(|met| met.first);
        sides.sides.extend(met.iter().map(|met| met.side));
        (self.kept.met, self.kept.by) = (met, by);
        (sides, read)
    }

    /// Returns what the hypotheses in the list at a place tell of the ways on from the hypotheses that they open after, where
    /// the chord ends at the frame `near` and they are stored at the slice `there`.
    fn opened(&mut self, list: u32, (near, there): (usize, usize)) -> Rc<Opened> {
        if let Some(found) = self.kept.found[After as usize].opened.get(&list) {
            return found.clone();
        }
        let is_beyond = self.is_beyond_kept(near, After);
        let futures = self.futures;
        for other in futures.opened(list).filter(|_| !is_beyond) {
            self.sides_place(other, there, After);
        }
        let questions = self.kept.found[After as usize].questions.clone();
        let mut runs: Vec<Run> = Vec::new();
        let mut first: Option<Exit> = None;
        let mut answers: Vec<Option<(usize, Exit, KeyHypothesisId)>> = vec![None; questions.len()];
        let mut improve = |(at, exit): (usize, Exit), index: usize, by: KeyHypothesisId| {
            let mine = &mut answers[index];
            let is_later = is_later_better(&questions[index], After);
            if mine.is_none_or(|(old, ..)| if is_later { at > old } else { at < old }) {
                *mine = Some((at, exit, by));
            }
        };
        self.kept.found[After as usize].sides.reader += 1;
        for other in futures.opened(list) {
            let run = |label: KeptLabel, is_empty: bool| Run { hypothesis: other, label, is_empty };
            let exit = |run: Run| Exit { far: near, next: Some(run) };
            if is_beyond {
                for label in self.labels_beyond(other, After) {
                    first.get_or_insert(exit(run(label, false)));
                    // Only the label is asked for, so a run of a label met already tells nothing new.
                    if self.kept.found[After as usize].sides.is_new_label(label) {
                        runs.push(run(label, false));
                        for (index, question) in questions.iter().enumerate() {
                            if let Some(at) = answer_past(question, (near, &label, false), After, None) {
                                improve((at, exit(run(label, false))), index, other);
                            }
                        }
                    }
                }
                continue;
            }
            // Sides that answer alike have nothing better to add than the first of them read.
            let kept = &mut self.kept.found[After as usize].sides;
            let Some(place) = kept.read(other, false) else { continue };
            let past = kept.past(place, near, (&questions, After));
            for (index, &past) in past.iter().enumerate() {
                let Side { label, is_empty, .. } = kept.list(place).sides[index];
                let run = run(label, is_empty);
                first.get_or_insert(exit(run));
                if kept.is_new_label(label) {
                    runs.push(run);
                }
                for (index, at) in
                    kept.read_past(past).into_iter().flat_map(|answers| answers.iter().enumerate())
                {
                    if let Some(at) = at {
                        improve((*at, exit(run)), index, other);
                    }
                }
            }
        }
        let opened = Rc::new(Opened { first: first.expect("a hypothesis in the list"), runs, answers });
        self.kept.found[After as usize].opened.insert(list, opened.clone());
        opened
    }

    /// Returns the places where the chord that a hypothesis holds at its own slice, `at`, may end on one side: every one up to
    /// the cut (`Asked::cuts`), and beyond it those that answer a question of where it ends.
    fn ends(&mut self, hypothesis: KeyHypothesisId, at: usize, direction: Direction) -> Rc<[End]> {
        let place = self.ends_place(hypothesis, at, direction);
        self.kept.found[direction as usize].ends.all[place as usize].0.clone()
    }

    /// Finds the `ends` of a hypothesis, and returns their place in `ListOf::all`.
    fn ends_place(&mut self, hypothesis: KeyHypothesisId, at: usize, direction: Direction) -> u32 {
        if let Some(found) = self.kept.found[direction as usize].ends.of.get(hypothesis) {
            return found;
        }
        let label = self.label(hypothesis);
        let (near, there) = self.edge(at, direction);
        // Seen from here, whether a run of the chord is brief.
        let inner = if direction == After { self.first_frames[at] } else { self.first_frames[at + 1] };
        let brief = self.asked.brief;
        let cut = self.asked.cuts[direction as usize];
        let is_cut = if direction == After { inner >= cut } else { inner <= cut };
        if is_cut {
            let place = self.sides_place(hypothesis, at, direction);
            let kept = &mut self.kept.found[direction as usize];
            let (list, questions) = (kept.sides.list(place), kept.questions.clone());
            let last = |side: &Side| {
                let answers =
                    questions.iter().zip(list.answers(side)).filter(|(question, _)| question.is_of_end());
                let mut exits: Vec<Exit> = Vec::new();
                answers.for_each(|(_, answer)| add_new(&mut exits, answer.map(|(_, exit)| exit)));
                let label = side.label;
                exits.into_iter().map(move |exit| (exit, label))
            };
            let lists = &mut kept.next;
            let end = |(exit, label): (Exit, KeptLabel)| {
                let list = lists.place(exit.next.as_slice());
                lists.end((exit.far, label), list)
            };
            let ends: Rc<[End]> = list.sides.iter().flat_map(last).map(end).collect();
            return kept.ends.keep(hypothesis, ends);
        }
        let is_asked = |far: usize, all: &[Run], run: &Run| {
            all.len() < 2 || far.abs_diff(inner) <= brief || is_asked_next(label, all, run, direction)
        };
        if let Some(ends) = self.ends_of_one(hypothesis, (near, there), (direction, inner), is_asked) {
            return ends;
        }
        let is_beyond = self.is_beyond_kept(near, direction);
        let (heard, futures) = (self.heard, self.futures);
        let neighbours = || neighbours((&heard, futures), hypothesis, direction);
        for (other, goes_on) in neighbours() {
            if goes_on || !is_beyond && self.has_empty_run(other, there, direction) {
                self.ends_place(other, there, direction);
            }
        }
        let mut read: Vec<u32> = Vec::new();
        let mut ends: Vec<Ending> = Vec::new();
        let found = &mut self.kept.found[direction as usize];
        (found.sides.reader, found.ends.reader) = (found.sides.reader + 1, found.ends.reader + 1);
        for (other, goes_on) in neighbours() {
            if goes_on {
                let kept = &mut self.kept.found[direction as usize];
                let Some((place, theirs)) = kept.ends.read(other) else { continue };
                read.push(place);
                for end in theirs.iter() {
                    let label = if direction == After { end.label } else { label };
                    let (runs, names) = &kept.next.all[end.list as usize];
                    Ending::at(&mut ends, end.far, label).read((runs, *names), is_asked);
                }
                continue;
            }
            if is_beyond {
                for beyond in self.labels_beyond(other, direction) {
                    // A label tried is there already, or isn't asked for beside more.
                    if self.kept.found[direction as usize].sides.is_new_label(beyond) {
                        let run = Run { hypothesis: other, label: beyond, is_empty: false };
                        Ending::at(&mut ends, near, label).add(&[run], is_asked);
                    }
                }
                continue;
            }
            let kept = &mut self.kept.found[direction as usize];
            // The ends that stand behind a run too short to fill a frame are not told by what its sides answer.
            let Some(place) = kept.sides.read_or_empty(other) else { continue };
            for index in 0..kept.sides.list(place).sides.len() {
                let side = kept.sides.list(place).sides[index];
                if !side.is_empty {
                    if kept.sides.is_new_label(side.label) {
                        let run = Run { hypothesis: other, label: side.label, is_empty: false };
                        Ending::at(&mut ends, near, label).add(&[run], is_asked);
                    }
                    continue;
                }
                for end in kept.ends.known(other).iter() {
                    if (end.far, end.label) == (near, side.label) {
                        let (runs, names) = &kept.next.all[end.list as usize];
                        Ending::at(&mut ends, near, label).read((runs, *names), is_asked);
                    }
                }
            }
        }
        if ends.is_empty() {
            Ending::at(&mut ends, self.outer_end(hypothesis, near, direction), label);
        }
        let lists = &mut self.kept.found[direction as usize].next;
        let kept = |Ending { far, label, next, .. }: Ending| {
            let list = lists.place(&next);
            lists.end((far, label), list)
        };
        let ends: Vec<End> = ends.into_iter().map(kept).collect();
        let kept = &mut self.kept.found[direction as usize].ends;
        match read.into_iter().find(|&theirs| kept.all[theirs as usize].0[..] == ends[..]) {
            Some(place) => {
                kept.of.set(hypothesis, place);
                place
            }
            None => kept.keep(hypothesis, ends.into()),
        }
    }

    /// Finds the `ends` of a hypothesis whose chord goes on at one hypothesis at most on that side, as nearly every one does,
    /// and where after the moment no hypothesis next to it is too short to fill a frame: then no two of the places are the
    /// same, and each is found once for all the hypotheses with the same label. Returns their place, or `None` where it isn't
    /// such a hypothesis.
    fn ends_of_one(
        &mut self,
        hypothesis: KeyHypothesisId,
        (near, there): (usize, usize),
        (direction, inner): (Direction, usize),
        is_asked: impl IsAsked,
    ) -> Option<u32> {
        let futures = self.futures;
        let (other, opens) = match direction {
            Before => {
                let mut before = futures.links().before(&self.heard, hypothesis);
                let (other, _) = before.next().filter(|(_, goes_on)| *goes_on)?;
                before.next().is_none().then_some((Some(other), None))?
            }
            After => {
                let mut goes_on = futures.goes_on(hypothesis);
                let other = goes_on.next();
                let is_one = goes_on.next().is_none();
                let is_short = self.first_frames.get(there) == self.first_frames.get(there + 1);
                (is_one && !is_short).then(|| (other, futures.opens(hypothesis)))?
            }
        };
        if other.is_none() && opens.is_none() {
            return None;
        }
        let label = self.label(hypothesis);
        let theirs = other.map(|other| self.ends_place(other, there, direction));
        let opened = opens.map(|(list, first)| (list, first, self.opened(list, (near, there))));
        let kept = &mut self.kept.found[direction as usize];
        let next = &mut kept.next;
        let mut asked = |list: u32, far: usize| {
            let is_brief = far.abs_diff(inner) <= self.asked.brief;
            if let Some(&found) = next.asked.get(&(list, label.0.number, is_brief)) {
                return next.end((far, label), found);
            }
            let mut ending = Ending::new(far, label);
            ending.add(&next.all[list as usize].0.clone(), &is_asked);
            let found = next.place(&ending.next);
            next.asked.insert((list, label.0.number, is_brief), found);
            next.end((far, label), found)
        };
        let theirs_all = theirs.map(|place| kept.ends.all[place as usize].0.clone());
        let mut ends: Vec<End> = Vec::new();
        for end in theirs_all.iter().flat_map(|ends| ends.iter()) {
            let label = if direction == After { end.label } else { label };
            ends.push(End { label, ..asked(end.list, end.far) });
        }
        if let Some((list, first, opened)) = opened {
            let place = match next.opened.get(&(list, label.0.number)) {
                Some(&found) => found,
                None => {
                    let mut ending = Ending::new(near, label);
                    ending.add(&opened.runs, &is_asked);
                    let found = next.place(&ending.next);
                    next.opened.insert((list, label.0.number), found);
                    found
                }
            };
            // The hypotheses that follow are read the last stored first.
            let at = if other.is_some_and(|other| first.0 < other.0) { ends.len() } else { 0 };
            ends.insert(at, next.end((near, label), place));
        }
        let place =
            theirs.zip(theirs_all).filter(|(_, theirs)| theirs[..] == ends[..]).map(|(place, _)| place);
        Some(match place {
            Some(place) => {
                kept.ends.of.set(hypothesis, place);
                place
            }
            None => kept.ends.keep(hypothesis, ends.into()),
        })
    }

    /// Reports whether a run of the chord of a hypothesis is too short to fill a frame.
    fn has_empty_run(&mut self, hypothesis: KeyHypothesisId, at: usize, direction: Direction) -> bool {
        let place = self.sides_place(hypothesis, at, direction);
        self.kept.found[direction as usize].sides.all[place as usize].has_empty
    }

    /// Finds the hypotheses, each with its slice, next to which the chord that `giver` holds at the moment ends as `end` says,
    /// and those next to a run beyond it too short to fill a frame: the runs `beside` them may stand next to the chord.
    fn places_next(
        &mut self,
        (giver, direction): (KeyHypothesisId, Direction),
        end: &End,
    ) -> Vec<(KeyHypothesisId, usize)> {
        let (mut first, mut at) = (giver, self.heard.now());
        // Up to the end, nearly every chord goes on at one hypothesis at a time.
        while self.edge(at, direction).0 != end.far {
            match self.step(first, direction) {
                Some(Some(next)) => (first, at) = (next, self.edge(at, direction).1),
                Some(None) => return vec![],
                None => break,
            }
        }
        let mut places: Vec<(KeyHypothesisId, usize)> = Vec::new();
        let mut met: Vec<(KeyHypothesisId, bool)> = Vec::new();
        // Each hypothesis with its slice, and whether the chord has ended before it.
        let mut ahead = vec![(first, at, false)];
        while let Some((hypothesis, at, has_ended)) = ahead.pop() {
            let (near, there) = self.edge(at, direction);
            let is_past = if direction == After { near > end.far } else { near < end.far };
            if is_past {
                continue;
            }
            let is_end =
                near == end.far && (has_ended || direction == Before || self.label(hypothesis) == end.label);
            let mut has_empty = false;
            if is_end {
                has_empty = self.beside((hypothesis, at), direction).1;
                places.push((hypothesis, at));
            }
            let mut go_on = |other: KeyHypothesisId, has_ended: bool| {
                if !met.contains(&(other, has_ended)) {
                    met.push((other, has_ended));
                    ahead.push((other, there, has_ended));
                }
            };
            if !has_empty {
                match self.step(hypothesis, direction) {
                    Some(next) => {
                        next.into_iter().for_each(|next| go_on(next, has_ended));
                        continue;
                    }
                    None if direction == After => {
                        self.futures.goes_on(hypothesis).for_each(|next| go_on(next, has_ended));
                        continue;
                    }
                    None => {}
                }
            }
            let (heard, futures) = (self.heard, self.futures);
            for (other, goes_on) in neighbours((&heard, futures), hypothesis, direction) {
                if goes_on {
                    go_on(other, has_ended);
                } else if has_empty && self.has_empty_run(other, there, direction) {
                    go_on(other, true);
                }
            }
        }
        places
    }

    /// Returns the hypothesis on that side at which the chord goes on, if there is one, or `None` where there are more.
    fn step(&mut self, hypothesis: KeyHypothesisId, direction: Direction) -> Option<Option<KeyHypothesisId>> {
        const NOWHERE: u32 = u32::MAX - 1;
        const TO_MANY: u32 = u32::MAX - 2;
        let futures = self.futures;
        let steps = &mut self.kept.found[direction as usize].steps;
        let step = steps.get(hypothesis).unwrap_or_else(|| {
            let of = |mut on: &mut dyn Iterator<Item = KeyHypothesisId>| match (on.next(), (&mut on).next()) {
                (Some(_), Some(_)) => TO_MANY,
                (next, _) => next.map_or(NOWHERE, |next| next.0),
            };
            let step = match direction {
                After => of(&mut futures.goes_on(hypothesis)),
                Before => {
                    let before = futures.links().before(&self.heard, hypothesis);
                    of(&mut before.filter(|(_, goes_on)| *goes_on).map(|(before, _)| before))
                }
            };
            steps.set(hypothesis, step);
            step
        });
        match step {
            TO_MANY => None,
            NOWHERE => Some(None),
            next => Some(Some(KeyHypothesisId::new(next))),
        }
    }

    /// Returns every run of another chord next to a hypothesis at a slice, and whether any is too short to fill a frame.
    fn beside(
        &mut self,
        (hypothesis, at): (KeyHypothesisId, usize),
        direction: Direction,
    ) -> (Rc<[Run]>, bool) {
        let (near, there) = self.edge(at, direction);
        let (heard, futures) = (self.heard, self.futures);
        let list = match direction {
            // Hypotheses that the same ones open after share what is next to them.
            After => match futures.opens(hypothesis) {
                Some((list, _)) => list,
                None => return ([].into(), false),
            },
            Before => hypothesis.0,
        };
        if let Some(found) = self.kept.found[direction as usize].beside.get(&list) {
            return found.clone();
        }
        let mut runs: Vec<Run> = Vec::new();
        for (other, _) in neighbours((&heard, futures), hypothesis, direction).filter(|(_, goes_on)| !goes_on)
        {
            runs.extend(self.runs_of(other, there, near, direction));
        }
        let has_empty = runs.iter().any(|run| run.is_empty);
        let runs = (runs.into(), has_empty);
        self.kept.found[direction as usize].beside.insert(list, runs.clone());
        runs
    }

    /// Returns the first of the runs `beside` a hypothesis with each label, but for those too short to fill a frame.
    fn labels_beside(&mut self, place: (KeyHypothesisId, usize), direction: Direction) -> Rc<[Run]> {
        let list = match direction {
            After => self.futures.opens(place.0).map(|(list, _)| list),
            Before => Some(place.0.0),
        };
        let Some(list) = list else { return [].into() };
        if let Some(found) = self.kept.found[direction as usize].labels_beside.get(&list) {
            return found.clone();
        }
        let runs = first_of_each_label(&self.beside(place, direction).0);
        self.kept.found[direction as usize].labels_beside.insert(list, runs.clone());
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
            let place = self.sides_place(hypothesis, at, direction);
            let sides = self.kept.found[direction as usize].sides.list(place).sides;
            return sides.iter().map(|side| run(side.label, side.is_empty)).collect();
        }
        self.labels_beyond(hypothesis, direction).into_iter().map(|label| run(label, false)).collect()
    }

    /// Returns the labels that the chord of a hypothesis may have, where nothing more is asked of it.
    fn labels_beyond(&self, hypothesis: KeyHypothesisId, direction: Direction) -> Vec<KeptLabel> {
        if direction == Before {
            return vec![self.label(hypothesis)];
        }
        let names = self.futures.names_at_ends(&self.heard, hypothesis);
        names.into_iter().map(|place| self.kept.labels[place as usize]).collect()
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
}

/// Returns the hypotheses at the slice next to a hypothesis's on ways to it or from it, each with whether the chord goes
/// on there.
fn neighbours<'n>(
    (heard, futures): (&'n Heard, &'n Futures),
    hypothesis: KeyHypothesisId,
    direction: Direction,
) -> impl Iterator<Item = (KeyHypothesisId, bool)> + 'n {
    match direction {
        After => Neighbours::After(futures.next_of(hypothesis)),
        Before => Neighbours::Before(futures.links().before(heard, hypothesis)),
    }
}

/// The hypotheses next to one, read forward or back.
enum Neighbours<A, B> {
    After(A),
    Before(B),
}

impl<T, A: Iterator<Item = T>, B: Iterator<Item = T>> Iterator for Neighbours<A, B> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        match self {
            Neighbours::After(after) => after.next(),
            Neighbours::Before(before) => before.next(),
        }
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
fn is_asked_next(label: KeptLabel, next: &[Run], run: &Run, direction: Direction) -> bool {
    let root = pitch_class(run.label.root);
    let is_off_dominant = |run: &Run| pitch_class(run.label.root) != pitch_class(label.bass());
    is_named_alike(&run.label, &label)
        || match direction {
            Before => {
                run.label.tonicized.is_some_and(|key| pitch_class(key.tonic) == pitch_class(label.root))
                    || label.inversion == 2 && is_off_dominant(run) && !next.iter().any(is_off_dominant)
            }
            After => label.inversion == 2 && run.label.inversion == 0 && root == pitch_class(label.bass()),
        }
}

/// Returns the first of the runs with each label, but for those too short to fill a frame.
fn first_of_each_label(runs: &[Run]) -> Rc<[Run]> {
    let mut met: FastHashSet<KeptLabel> = FastHashSet::default();
    runs.iter().filter(|run| !run.is_empty && met.insert(run.label)).copied().collect()
}
