//! The ways in which the interpretations that a reading is offered from went on from the moment
//! (docs/measures.md, "A reading offered, judged as a reading of the piece").
//!
//! A reading is offered from states held at the moment's own slice, and such a state may have gone on in several ways to
//! a state held at the judging point. The labels that its own history gives the music before, the reading, and the
//! labels of one of those ways make one reading of the piece. The reading offered is judged within each, the best
//! verdict counting. There are far too many to list (thousands within two bars), so those that can count are found from
//! what the verdicts read. A verdict reads where the chord begins and ends, and a few relations of the label to those
//! around it (`Relation`), each of which counts on its own and only ever makes the verdict better
//! (`practical::kind_against`, with `Refinements::ADOPTED`). So the best verdict is reached in some reading of the piece
//! that holds one relation, whatever else it holds, or in one where the chord begins and ends at certain places. `Ways`
//! finds one reading of the piece for each relation that some reading holds, and one for each pair of places that verdicts
//! tell apart (`Asked::extent`). Beyond the experts' own runs (`Asked::cut`) it keeps one place for each question, so it
//! can miss a rare better way. Each is a reading that the listener held from end to end, never a mix of several. A test lists
//! every reading of the piece where there are few, and finds the same verdicts (`tests/offered/ways.rs`).

use super::contexts::{Path, Stretch};
use crate::differences::key::split::is_identical_chord;
use crate::equivalence::FrameSounds;
use crate::equivalence::detail::{is_embellishing, is_supported};
use crate::equivalence::six_four::is_dominant_of;
use crate::practical::chord::{fits_as_well, is_dominant_pair, rests_on_fit};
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
}

/// What is asked of the ways on from a chord, whichever the label offered.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Question {
    /// The nearest frame of a label that applies its chord to the key.
    Applied(Key),
    /// The nearest place where the reading makes the expert's change of key, every chord up to there common to both keys.
    Changes(Change),
    /// The farthest place up to which the reading stays in the new key of the change, with chords common to both keys:
    /// twice the frame, and one more where it stays in the key at the frame itself.
    Stays(Change),
    /// The farthest place where the chord ends: a seventh may sound late in it.
    Farthest,
    /// The nearest place where the chord, a six-four, goes on to the dominant over the same bass, where an expert has the
    /// dominant.
    SixFour,
}

impl Question {
    /// Reports whether the later of two answers is the better one.
    fn is_later_better(&self) -> bool {
        matches!(self, Question::Stays(_) | Question::Farthest)
    }

    /// Reports whether the question is where the chord ends, and so asked beyond `Asked::cut` as well.
    fn is_of_end(&self) -> bool {
        matches!(self, Question::Farthest | Question::SixFour)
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
    /// The changes of key that an expert makes last before the moment and next after it: the reading may make the same
    /// one on the other side of the moment (`JudgedReading::shares_change`).
    made: Vec<Change>,
    coming: Vec<Change>,
    /// `Applied` for each of `keys`, `Changes` for each of `made`, `Stays` for each of `coming`, and those of the chord's end.
    questions: Rc<[Question]>,
    /// The frame beyond which it makes no difference to a verdict where the chord ends, but for what `Question::is_of_end`
    /// asks: where the experts' runs end, or as far as a brief chord may last from the moment.
    cut: usize,
    /// How far from the moment the verdicts look, and how long a brief chord may last, in frames.
    reach: usize,
    brief: usize,
}

/// What a verdict takes from where a chord begins and ends (`practical::chord::chord_verdict`): two places alike in it
/// give a label the same verdict.
type Extent = (Vec<bool>, [bool; 3]);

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
            made: vec![],
            coming: vec![],
            questions: Rc::default(),
            cut: 0,
            reach,
            brief,
        };
        for ((_, labels), equivalents) in piece.analyses.iter().zip(&piece.equivalents) {
            let changes = equivalents.key_changes();
            for (frame, label) in labels.iter().enumerate().take(moment.1).skip(moment.0) {
                let Some(label) = *label else { continue };
                add_new(&mut asked.labels, label);
                add_new(&mut asked.runs, (equivalents.runs().span_at(frame), label));
                add_new(&mut asked.keys, label.key);
                let Some((area, before, after)) = changes.around(frame) else { continue };
                if let Some(from) = before {
                    let change = Change { from, to: area.key, start: 0, at: area.start, end: area.end };
                    add_new(&mut asked.made, change);
                }
                if let Some(to) = after {
                    let change =
                        Change { from: area.key, to, start: area.start, at: area.end, end: usize::MAX };
                    add_new(&mut asked.coming, change);
                }
            }
        }
        let keys = asked.keys.iter().map(|&key| Question::Applied(key));
        let changes = asked.made.iter().map(|&change| Question::Changes(change));
        let stays = asked.coming.iter().map(|&change| Question::Stays(change));
        let ends = [Question::Farthest, Question::SixFour];
        asked.questions = keys.chain(changes).chain(stays).chain(ends).collect();
        asked.cut = asked.runs.iter().fold(moment.0 + brief, |cut, (run, _)| cut.max(run.1));
        asked
    }

    /// Returns what a verdict on `label` takes from the frames that its chord lasts: for each expert's label that no other
    /// relation joins to it, whether it fits the notes under both as well, whether its bass is the lowest note where it
    /// begins, whether under another, and whether its seventh sounds in it. `sounded` counts the frames in which each pitch
    /// class sounds before each frame.
    fn extent(&self, label: Label, (start, end): (usize, usize), sounded: &[[u32; 12]]) -> Extent {
        // The expert's own chord is right however long it lasts.
        if self.labels.iter().all(|expert| is_identical_chord(expert, &label)) {
            return Extent::default();
        }
        let weights = |start: usize, end: usize| -> PcWeights {
            std::array::from_fn(|pc| f64::from(sounded[end][pc] - sounded[start][pc]))
        };
        let fits = |((first, last), expert): &((usize, usize), Label)| {
            fits_as_well(&label, expert, &weights(start.max(*first), end.min(*last)))
        };
        let unrelated = self.runs.iter().filter(|(_, expert)| rests_on_fit(expert, &label));
        let is_lowest = self.sounds.lowest[start] == Some(pitch_class(label.bass()));
        let is_under_another = self.sounds.sounding[start].count_ones() >= 2;
        let seventh = label.chord().members().nth(3).map(pitch_class);
        let sounds = |pc: u8| weights(start, end)[pc as usize] > 0.0;
        (
            unrelated.map(fits).collect(),
            [is_lowest, is_lowest && is_under_another, seventh.is_some_and(sounds)],
        )
    }

    /// Reports whether nothing is asked of the labels from the frame on but what stands next to the chord.
    fn is_beyond(&self, frame: usize) -> bool {
        frame >= self.moment.1 + self.reach
    }
}

fn add_new<T: PartialEq>(all: &mut Vec<T>, item: T) {
    if !all.contains(&item) {
        all.push(item);
    }
}

/// Reports whether the label, read in another key, applies its chord to the tonic of `key`.
fn applies_to(label: &Label, key: Key) -> bool {
    label.key != key && label.tonicized.is_some_and(|t| t.tonic == key.tonic)
}

/// Returns the label at an address of its own, the same each time. Runs hold their labels by address, since millions of runs are
/// held for some pieces; each label is kept for good, and there are only some thousands.
fn kept_label(label: Label) -> &'static Label {
    thread_local! {
        static KEPT: RefCell<FastHashSet<&'static Label>> = RefCell::default();
    }
    KEPT.with_borrow_mut(|kept| {
        kept.get(&label).copied().unwrap_or_else(|| {
            let label: &'static Label = Box::leak(Box::new(label));
            kept.insert(label);
            label
        })
    })
}

/// A run of one label on a way on: the hypothesis on the way where it begins, its label, and whether it is too short to fill a
/// frame.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Run {
    hypothesis: KeyHypothesisId,
    label: &'static Label,
    is_empty: bool,
}

/// Where a way leaves a run: the frame at which the run ends, and the run that comes next, if any.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Exit {
    end: usize,
    next: Option<Run>,
}

/// The best answer to a question on the ways on from a run, with where the way that gives it leaves the run.
type Answer = Option<(usize, Exit)>;

/// What the ways on that give the chord of a hypothesis one label answer to each question. A chord is named as it is where
/// it ends, so the ways that name it otherwise are told apart.
#[derive(Clone, PartialEq, Debug)]
struct Named {
    label: Label,
    /// Whether the chord ends before it fills a frame.
    is_empty: bool,
    /// Where the first way leaves the chord.
    first: Exit,
    /// The answers to the questions of `Asked::questions`, in their order.
    answers: Vec<Answer>,
}

impl Named {
    /// Takes the answers of other ways where they are better: `answer(index)` is their answer to a question.
    fn improve(&mut self, questions: &[Question], answer: impl Fn(usize, &Question) -> Answer) {
        for (index, (question, mine)) in questions.iter().zip(&mut self.answers).enumerate() {
            let is_better =
                |old: usize, new: usize| if question.is_later_better() { new > old } else { new < old };
            let theirs = answer(index, question);
            if theirs.is_some_and(|(new, _)| mine.is_none_or(|(old, _)| is_better(old, new))) {
                *mine = theirs;
            }
        }
    }

    /// Adds the ways on which the chord ends at the frame `end` and `run` comes next, which go on from there as `beyond`
    /// says, or further than anything is asked where it is `None`.
    fn meet(&mut self, (end, run): (usize, Run), beyond: Option<&Named>, asked: &Asked) {
        let label = run.label;
        let exit = Exit { end, next: Some(run) };
        let chord = self.label;
        let further = |index: usize| beyond.and_then(|named| named.answers[index]).map(|(at, _)| at);
        self.improve(&asked.questions, |index, question| {
            let at = match question {
                Question::Farthest => Some(end),
                Question::SixFour => goes_to_dominant(&chord, (label, end), asked).then_some(end),
                _ if run.is_empty => further(index),
                Question::Applied(key) => {
                    if applies_to(label, *key) {
                        Some(end)
                    } else {
                        further(index)
                    }
                }
                Question::Changes(change) => {
                    let goes_on = label.key == change.from && change.is_common(label);
                    if label.key == change.to { Some(end) } else { further(index).filter(|_| goes_on) }
                }
                Question::Stays(change) => Some(match label.key == change.to {
                    true if change.is_common(label) => further(index).unwrap_or(2 * end + 1),
                    true => 2 * end + 1,
                    false => 2 * end,
                }),
            };
            at.map(|at| (at, exit))
        });
    }
}

/// Reports whether a chord is a six-four that goes on at the frame to `next`, the dominant over the same bass, where an expert
/// has the dominant. The label offered may name the chord in the key of what follows, though the hypothesis names it in another.
fn goes_to_dominant(chord: &Label, (next, frame): (&Label, usize), asked: &Asked) -> bool {
    if chord.inversion != 2 || asked.sounds.lowest.get(frame) != Some(&Some(pitch_class(chord.bass()))) {
        return false;
    }
    let six_four = Label::new(next.key, next.tonicized, chord.chord(), chord.bass());
    let has_dominant = |labels: &&[Option<Label>]| {
        labels.get(frame).copied().flatten().is_some_and(|label| is_dominant_of(&label, &six_four))
    };
    is_tonic_six_four(&six_four) && is_dominant_of(next, &six_four) && asked.experts.iter().any(has_dominant)
}

/// A place where the chord of a hypothesis may end, with the label it has there and the runs that may come next, those too
/// short to fill a frame passed over: the first with each label that a verdict may ask for (`is_asked_next`).
#[derive(Clone, PartialEq, Debug)]
struct End {
    frame: usize,
    label: Label,
    next: Vec<Run>,
}

/// The hypotheses that follow one, each with whether the chord goes on there.
type Following = Rc<[(KeyHypothesisId, bool)]>;

/// The music before the moment as one hypothesis hears it: where the chord it holds at the moment begins, and the runs before
/// it in order, as far back as the verdicts look, and one more.
#[derive(Clone)]
struct Before {
    start: usize,
    runs: Stretch,
}

impl Before {
    fn last(&self) -> Option<&Label> {
        self.runs.last().map(|(_, _, label)| label)
    }

    /// Reports whether the reading stays in the old key of the change from before the change is made, with chords common to
    /// both keys from there on.
    fn stays_through(&self, change: &Change) -> bool {
        let mut from = self.start;
        for (start, _, label) in self.runs.iter().rev() {
            if label.key != change.from || !change.is_common(label) {
                return from < change.at || from == change.at && label.key == change.from;
            }
            from = *start;
        }
        from < change.at
    }

    /// Returns where the reading makes the change of key, if every chord since is common to both keys.
    fn changed_at(&self, change: &Change) -> Option<usize> {
        let mut at = self.start;
        for (start, _, label) in self.runs.iter().rev() {
            if label.key == change.from {
                return Some(at);
            }
            if label.key != change.to || !change.is_common(label) {
                return None;
            }
            at = *start;
        }
        None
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

/// A way on: where it leaves the chord of the moment, and which way to follow from there.
type Way = (Exit, Toward);

/// A reading of the piece: the hypothesis at the moment, whose history it holds, and the way on.
type Reading = (KeyHypothesisId, Way);

/// What was found of the ways on in a piece from one judging point, kept from each moment for those after it, which mostly ask
/// the same of the same hypotheses.
#[derive(Default)]
pub struct Kept {
    questions: Rc<[Question]>,
    /// The frame beyond which nothing is asked, and the first frame of the moment from which this was begun.
    limit: usize,
    since: usize,
    /// Whether the music heard was the whole piece.
    is_over: bool,
    following: FastHashMap<KeyHypothesisId, Following>,
    named: FastHashMap<KeyHypothesisId, Rc<[Named]>>,
    ends: FastHashMap<KeyHypothesisId, Rc<[End]>>,
    /// The `Asked::cut` that `ends` holds for.
    cut: usize,
    /// The chord and the label of the segment that each hypothesis met ends in.
    segments: FastHashMap<KeyHypothesisId, (Chord, Label)>,
    /// In how many frames before each frame of the piece each pitch class sounds.
    sounded: Vec<[u32; 12]>,
}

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
        // What follows a hypothesis by the judging point is the same at each moment only at the end.
        let is_same_music = self.is_over && is_over && start >= self.since;
        if !is_same_music || self.questions != asked.questions || end + asked.reach > self.limit {
            // At the end, what is found serves the moments of the next bars as well.
            let limit = end + if is_over { 2 * asked.reach } else { asked.reach };
            let (questions, sounded) = (asked.questions.clone(), std::mem::take(&mut self.sounded));
            *self = Kept { questions, limit, since: start, is_over, sounded, ..Kept::default() };
        }
        if self.cut != asked.cut {
            self.cut = asked.cut;
            self.ends.clear();
        }
    }
}

/// The ways on from the hypotheses held at one moment, up to one judging point.
pub struct Ways<'a> {
    heard: Heard<'a>,
    futures: &'a Futures,
    /// The first frame of each slice, and past the last.
    first_frames: &'a [usize],
    asked: Asked<'a>,
    kept: &'a mut Kept,
    before: FastHashMap<KeyHypothesisId, Before>,
    /// What `follow` returned.
    stretches: FastHashMap<Way, Stretch>,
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
        let (before, stretches) = Default::default();
        Ways { heard, futures, first_frames, asked, kept, before, stretches }
    }

    /// Returns the readings of the piece within which `label` is judged where it is offered from each of `givers`,
    /// hypotheses held at the moment's slice, with `label` over the chord of the moment: on the ways where the giver
    /// names the chord so, or on every way where it names it so on none, as with an answer to an open question.
    /// Neither they nor their order depend on the order of `givers`.
    pub fn paths(&mut self, givers: &[KeyHypothesisId], label: Label) -> Vec<Path> {
        let mut givers = givers.to_vec();
        givers.sort_unstable_by_key(|giver| giver.0);
        givers.dedup();
        // Where every expert who labels the moment gives the label itself, no reading of the piece makes the verdict better.
        givers.truncate(if self.asked.labels == [label] { 1 } else { givers.len() });
        // The best reading for each relation, with how near it comes, less being better, and one for each extent of the chord.
        let mut related: Vec<(Relation, usize, Reading)> = Vec::new();
        let mut lasting: Vec<(Extent, Reading)> = Vec::new();
        let mut extents: FastHashSet<(usize, usize)> = FastHashSet::default();
        for giver in givers {
            let ends = self.ends_as(giver, label);
            self.relations(giver, label, &ends, &mut |relation, distance, way| match related
                .iter_mut()
                .find(|(other, _, _)| *other == relation)
            {
                Some(best) if distance < best.1 => *best = (relation, distance, (giver, way)),
                Some(_) => {}
                None => related.push((relation, distance, (giver, way))),
            });
            let before = self.before(giver);
            // The chord goes back over a run of the same label next to it.
            let same = before.runs.last().filter(|(_, _, last)| *last == label);
            let start = same.map_or(before.start, |(start, _, _)| *start);
            for (end, way) in self.lasts(giver, label, &ends) {
                if extents.insert((start, end)) {
                    let extent = self.asked.extent(label, (start, end), &self.kept.sounded);
                    if !lasting.iter().any(|(other, _)| *other == extent) {
                        lasting.push((extent, (giver, way)));
                    }
                }
            }
        }
        let readings = lasting.into_iter().map(|(_, reading)| reading);
        let readings = readings.chain(related.into_iter().map(|(_, _, reading)| reading));
        let mut met: FastHashSet<Path> = FastHashSet::default();
        let mut paths: Vec<Path> = Vec::new();
        for (giver, way) in readings {
            let before = self.before(giver);
            let chord = [(before.start, way.0.end, label)].into();
            let path = Path::new(before.runs, chord, self.follow(way));
            if met.insert(path.clone()) {
                paths.push(path);
            }
        }
        paths
    }

    /// Returns the music before the moment as the hypothesis hears it.
    fn before(&mut self, hypothesis: KeyHypothesisId) -> Before {
        if let Some(found) = self.before.get(&hypothesis) {
            return found.clone();
        }
        let (heard, moment) = (self.heard, self.asked.moment);
        let begins = |last| self.first_frames[heard.segment(last).heard.start as usize];
        let mut segments = heard.path_back(hypothesis);
        let start = segments.next().map_or(moment.0, |own| begins(own).min(moment.0));
        let mut runs = Vec::new();
        let mut end = start;
        for last in segments {
            let from = begins(last).min(end);
            if from < end {
                runs.push((from, end, heard.segment(last).label()));
            }
            if end + self.asked.reach < moment.0 {
                break;
            }
            end = from;
        }
        runs.reverse();
        let before = Before { start, runs: runs.into() };
        self.before.insert(hypothesis, before.clone());
        before
    }

    /// Returns the places where the chord that `giver` holds at the moment may end: only those of the ways on which it is
    /// named as `label`, where it is so named on some.
    fn ends_as(&mut self, giver: KeyHypothesisId, label: Label) -> Vec<End> {
        let mut ends = self.ends(giver, self.heard.now()).to_vec();
        if ends.iter().any(|end| end.label == label) {
            ends.retain(|end| end.label == label);
        }
        // Which runs are asked for was judged by the giver's own chord (`is_asked_next`). The label is mostly the same chord,
        // or the other chord of a dominant whose root is silent.
        let (chord, named) = self.segment(giver);
        let is_judged_alike = is_dominant_pair(&named, &label) && !is_tonic_six_four(&label);
        if chord != label.chord() && !is_judged_alike {
            for end in &mut ends {
                let mut next: Vec<Run> = Vec::new();
                for run in self.runs_next(giver, end, &|_| true) {
                    if !next.iter().any(|other| other.label == run.label) {
                        next.push(run);
                    }
                }
                end.next = next;
            }
        }
        ends
    }

    /// Returns where a run of `label` over the chord of the moment may end, with the way there: at each of the chord's
    /// `ends`, unless every way goes on with the same label there, and where a run of the same label next to it does.
    fn lasts(&mut self, giver: KeyHypothesisId, label: Label, ends: &[End]) -> Vec<(usize, Way)> {
        let mut lasts: Vec<(usize, Way)> = Vec::new();
        for end in ends {
            let other = end.next.iter().find(|run| *run.label != label);
            if other.is_some() || end.next.is_empty() {
                lasts.push((end.frame, (Exit { end: end.frame, next: other.copied() }, Toward::Any)));
            }
            if !end.next.iter().any(|run| *run.label == label) || self.asked.is_beyond(end.frame) {
                continue;
            }
            for run in self.runs_next(giver, end, &|run| *run.label == label) {
                let at = self.heard.slice_of(run.hypothesis);
                for further in self.ends(run.hypothesis, at).iter().filter(|further| further.label == label) {
                    if !lasts.iter().any(|(frame, _)| *frame == further.frame) {
                        let exit = Exit { end: end.frame, next: Some(run) };
                        lasts.push((further.frame, (exit, Toward::End(further.frame))));
                    }
                }
            }
        }
        lasts
    }

    /// Calls `add` with each relation that a verdict on `label` may count which holds on some way on from `giver`, with how
    /// near it comes, less being better, and the way. `ends` are the places where the chord may end.
    fn relations(
        &mut self,
        giver: KeyHypothesisId,
        label: Label,
        ends: &[End],
        add: &mut dyn FnMut(Relation, usize, Way),
    ) {
        let before = self.before(giver);
        let named = self.named(giver, self.heard.now());
        let asked = &self.asked;
        let (start, end) = asked.moment;
        let to = |end: &End, next: Option<&Run>| (Exit { end: end.frame, next: next.copied() }, Toward::Any);
        let Some(any) = ends.first().map(|end| to(end, end.next.first())) else { return };
        // A cadential six-four that comes after no chord on the dominant, asked of the frame where it resolves.
        let is_on_dominant = |before: &Label| pitch_class(before.root) == pitch_class(label.bass());
        if is_tonic_six_four(&label) && !before.last().is_some_and(is_on_dominant) {
            for end in ends {
                if let Some(resolution) = end.next.iter().find(|next| is_dominant_of(next.label, &label)) {
                    add(Relation::SixFour(end.frame), 0, to(end, Some(resolution)));
                }
            }
        }
        if let Some(last) = before.last() {
            // A brief chord inside the expert's, which is the one on either side of it.
            for end in ends.iter().filter(|end| end.frame - before.start <= asked.brief) {
                let frames = (before.start, end.frame);
                let next = end.next.iter().find(|next| is_embellishing(&label, last, next.label));
                let is_supported = is_supported(&label, last, &asked.sounds.sounding[frames.0..frames.1]);
                for (index, expert) in asked.labels.iter().enumerate() {
                    if is_supported && is_same_but_inversion(last, expert) && next.is_some() {
                        add(Relation::Brief(index, frames), 0, to(end, next));
                    }
                }
            }
        }
        // The way of the best answer to a question.
        let is_named = named.iter().any(|named| named.label == label);
        let best = |index: usize| {
            let counted = named.iter().filter(|named| !is_named || named.label == label);
            let answers = counted.filter_map(|named| named.answers[index]);
            let answers = answers.map(|(at, exit)| (at, (exit, Toward::Answer(index))));
            match asked.questions[index].is_later_better() {
                true => answers.max_by_key(|(at, _)| *at),
                false => answers.min_by_key(|(at, _)| *at),
            }
        };
        for (index, &key) in asked.keys.iter().enumerate().filter(|(_, key)| label.key != **key) {
            // The tonic of the key that the chord before it tonicizes.
            let around = [before.last().copied(), Some(label)];
            if tonicized_keys(&around, &LabelRuns::new(&around)).last() == Some(&Some(key)) {
                add(Relation::Entered(index), 0, any);
            }
            // A chord nearby applied to the expert's key.
            let applied = before.runs.iter().rfind(|(_, _, label)| applies_to(label, key));
            if let Some((_, until, _)) = applied.filter(|(_, until, _)| until + asked.reach > start) {
                add(Relation::AppliedBefore(index), start - until, any);
            }
            if let Some((at, way)) = best(index).filter(|(at, _)| *at < end + asked.reach) {
                add(Relation::AppliedAfter(index), at, way);
            }
        }
        // The change of key that an expert makes before the moment, made after it.
        for (index, change) in asked.made.iter().enumerate() {
            let is_open = label.key == change.from && change.is_common(&label);
            if is_open && before.stays_through(change) {
                let is_near = |at: usize| at <= change.at + asked.reach && at < change.end;
                if let Some((at, way)) = best(asked.keys.len() + index).filter(|(at, _)| is_near(*at)) {
                    add(Relation::ChangedAfter(index), at, way);
                }
            }
        }
        // The change of key that an expert makes after the moment, made before it.
        for (index, change) in asked.coming.iter().enumerate() {
            let is_open = label.key == change.to && change.is_common(&label);
            let is_near = |at: &usize| change.at <= at + asked.reach && *at > change.start;
            if let Some(at) = before.changed_at(change).filter(is_near).filter(|_| is_open) {
                let stays = best(asked.keys.len() + asked.made.len() + index);
                if let Some((_, way)) = stays.filter(|(until, _)| *until > 2 * change.at) {
                    add(Relation::ChangedBefore(index), end - at, way);
                }
            }
        }
    }

    /// Returns the runs of a way on from the moment's chord: as far as the verdicts look, and one more.
    fn follow(&mut self, way: Way) -> Stretch {
        if let Some(found) = self.stretches.get(&way) {
            return found.clone();
        }
        let mut runs = Vec::new();
        let (mut exit, mut toward) = way;
        while let Some(run) = exit.next {
            let start = exit.end;
            exit = match self.asked.is_beyond(start) {
                // Of a run that begins where nothing more is asked, only the label counts.
                true => Exit { end: start + 1, next: None },
                false => self.exit(run, toward),
            };
            if !run.is_empty {
                runs.push((start, exit.end, *run.label));
            }
            if matches!(toward, Toward::End(_)) {
                toward = Toward::Any;
            }
        }
        // Many ways give the same runs.
        let same = self.stretches.values().find(|other| other[..] == runs[..]).cloned();
        let stretch = same.unwrap_or_else(|| runs.into());
        self.stretches.insert(way, stretch.clone());
        stretch
    }

    /// Returns where a way leaves a run.
    fn exit(&mut self, run: Run, toward: Toward) -> Exit {
        let at = self.heard.slice_of(run.hypothesis);
        if let Toward::End(frame) = toward {
            let ends = self.ends(run.hypothesis, at);
            let end = ends.iter().find(|end| (end.frame, end.label) == (frame, *run.label));
            return Exit { end: frame, next: end.and_then(|end| end.next.first().copied()) };
        }
        let named = self.named(run.hypothesis, at);
        let is_run = |named: &&Named| (named.label, named.is_empty) == (*run.label, run.is_empty);
        let named = named.iter().find(is_run).expect("a run found on a way");
        let best = match toward {
            Toward::Answer(index) => named.answers[index].map(|(_, exit)| exit),
            _ => None,
        };
        best.unwrap_or(named.first)
    }

    fn segment(&mut self, hypothesis: KeyHypothesisId) -> (Chord, Label) {
        *self.kept.segments.entry(hypothesis).or_insert_with(|| {
            let segment = self.heard.segment(hypothesis);
            (segment.heard.chord, segment.label())
        })
    }

    /// Returns what the ways on from the chord that a hypothesis holds at its own slice, `at`, answer to the questions, for
    /// each label that the chord may have on them.
    fn named(&mut self, hypothesis: KeyHypothesisId, at: usize) -> Rc<[Named]> {
        if let Some(found) = self.kept.named.get(&hypothesis) {
            return found.clone();
        }
        let label = self.segment(hypothesis).1;
        let end = self.first_frames[at + 1];
        let is_short = self.first_frames[at] == end;
        let questions = self.kept.questions.clone();
        let mut all: Vec<Named> = Vec::new();
        let mut read: Vec<Rc<[Named]>> = Vec::new();
        for &(next, goes_on) in self.following(hypothesis).iter() {
            if goes_on {
                let theirs = self.named(next, at + 1);
                // Hypotheses on one run of a chord mostly go on alike.
                if read.iter().any(|read| Rc::ptr_eq(read, &theirs)) {
                    continue;
                }
                read.push(theirs.clone());
                for named in theirs.iter() {
                    let mine = (named.label, named.is_empty && is_short);
                    named_as(&mut all, mine, named.first, &questions)
                        .improve(&questions, |index, _| named.answers[index]);
                }
                continue;
            }
            let beyond = if end >= self.kept.limit { Rc::default() } else { self.named(next, at + 1) };
            for (index, run) in self.runs_of(next, at + 1).into_iter().enumerate() {
                let exit = Exit { end, next: Some(run) };
                let mine = named_as(&mut all, (label, is_short), exit, &questions);
                mine.meet((end, run), beyond.get(index), &self.asked);
            }
        }
        if all.is_empty() {
            let exit = Exit { end, next: None };
            named_as(&mut all, (label, is_short), exit, &questions).improve(&questions, |_, question| {
                match question {
                    // The last key goes on to the end of the piece.
                    Question::Stays(_) => Some((usize::MAX, exit)),
                    Question::Farthest => Some((end, exit)),
                    _ => None,
                }
            });
        }
        let same = read.into_iter().find(|theirs| theirs[..] == all[..]);
        let all: Rc<[Named]> = same.unwrap_or_else(|| all.into());
        self.kept.named.insert(hypothesis, all.clone());
        all
    }

    /// Returns the places where the chord that a hypothesis holds at its own slice, `at`, may end: every one up to the cut
    /// (`Asked::cut`), and beyond it those that answer a question of where it ends.
    fn ends(&mut self, hypothesis: KeyHypothesisId, at: usize) -> Rc<[End]> {
        if let Some(found) = self.kept.ends.get(&hypothesis) {
            return found.clone();
        }
        let named = self.segment(hypothesis);
        let (start, end) = (self.first_frames[at], self.first_frames[at + 1]);
        if start >= self.asked.cut {
            let mut ends: Vec<End> = Vec::new();
            for named in self.named(hypothesis, at).iter() {
                let answers = self.kept.questions.iter().zip(&named.answers);
                for (_, exit) in answers.filter(|(question, _)| question.is_of_end()).filter_map(|(_, a)| *a)
                {
                    let next = exit.next.into_iter().collect();
                    add_new(&mut ends, End { frame: exit.end, label: named.label, next });
                }
            }
            let ends: Rc<[End]> = ends.into();
            self.kept.ends.insert(hypothesis, ends.clone());
            return ends;
        }
        let brief = self.asked.brief;
        let mut read: Vec<Rc<[End]>> = Vec::new();
        let mut ends: Vec<End> = Vec::new();
        let mut add = |(frame, label): (usize, Label), next: &[Run]| {
            let found = ends.iter().position(|end| (end.frame, end.label) == (frame, label));
            let index = found.unwrap_or_else(|| {
                ends.push(End { frame, label, next: Vec::new() });
                ends.len() - 1
            });
            let all = &mut ends[index].next;
            for run in next {
                let is_asked = all.len() < 2 || frame - start <= brief || is_asked_next(named, run);
                if is_asked && !all.iter().any(|other| other.label == run.label) {
                    all.push(*run);
                }
            }
        };
        for &(next, goes_on) in self.following(hypothesis).iter() {
            if goes_on {
                let theirs = self.ends(next, at + 1);
                if read.iter().any(|read| Rc::ptr_eq(read, &theirs)) {
                    continue;
                }
                read.push(theirs.clone());
                theirs.iter().for_each(|theirs| add((theirs.frame, theirs.label), &theirs.next));
                continue;
            }
            for run in self.runs_of(next, at + 1) {
                if !run.is_empty {
                    add((end, named.1), &[run]);
                    continue;
                }
                for theirs in self.ends(next, at + 1).iter() {
                    if (theirs.frame, theirs.label) == (end, *run.label) {
                        add((end, named.1), &theirs.next);
                    }
                }
            }
        }
        if ends.is_empty() {
            ends.push(End { frame: end, label: named.1, next: Vec::new() });
        }
        ends.iter_mut().for_each(|end| end.next.shrink_to_fit());
        let same = read.into_iter().find(|theirs| theirs[..] == ends[..]);
        let ends: Rc<[End]> = same.unwrap_or_else(|| ends.into());
        self.kept.ends.insert(hypothesis, ends.clone());
        ends
    }

    /// Returns every run that `is_wanted` picks which may come next after the chord that `giver` holds at the moment, where the
    /// chord ends as `end` says, runs too short to fill a frame passed over.
    fn runs_next(&mut self, giver: KeyHypothesisId, end: &End, is_wanted: &dyn Fn(&Run) -> bool) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        let mut met: FastHashSet<(KeyHypothesisId, bool)> = FastHashSet::default();
        // Each hypothesis with its slice, and whether the chord has ended before it.
        let mut ahead = vec![(giver, self.heard.now(), false)];
        while let Some((hypothesis, at, has_ended)) = ahead.pop() {
            let is_end = self.first_frames[at + 1] == end.frame
                && (has_ended || self.segment(hypothesis).1 == end.label);
            for &(next, goes_on) in self.following(hypothesis).iter() {
                if goes_on {
                    ahead.extend(met.insert((next, has_ended)).then_some((next, at + 1, has_ended)));
                } else if is_end {
                    for run in self.runs_of(next, at + 1) {
                        if run.is_empty {
                            ahead.extend(met.insert((next, true)).then_some((next, at + 1, true)));
                        } else if is_wanted(&run) {
                            runs.push(run);
                        }
                    }
                }
            }
        }
        runs
    }

    /// Returns the runs that begin with a hypothesis at its own slice, `at`: one for each of `named`, or where nothing more is
    /// asked than its label, for each label that the chord may have.
    fn runs_of(&mut self, hypothesis: KeyHypothesisId, at: usize) -> Vec<Run> {
        let run = |label: Label, is_empty: bool| Run { hypothesis, label: kept_label(label), is_empty };
        if self.first_frames[at] < self.kept.limit {
            let named = self.named(hypothesis, at);
            return named.iter().map(|named| run(named.label, named.is_empty)).collect();
        }
        let mut runs: Vec<Run> = Vec::new();
        for end in self.futures.chord_ends(&self.heard, hypothesis) {
            add_new(&mut runs, run(end.label, false));
        }
        runs
    }

    /// Returns the hypotheses that follow one.
    fn following(&mut self, hypothesis: KeyHypothesisId) -> Following {
        if let Some(found) = self.kept.following.get(&hypothesis) {
            return found.clone();
        }
        let chord = self.segment(hypothesis).0;
        let futures = self.futures;
        let goes_on = |(next, link)| match link {
            Link::Extends => (next, true),
            Link::Opens => (next, false),
            Link::Merged => (next, self.segment(next).0 == chord),
        };
        let following: Following = futures.next_of(hypothesis).map(goes_on).collect();
        self.kept.following.insert(hypothesis, following.clone());
        following
    }
}

/// Reports whether one label may be offered in place of both: they are the same chord over the same bass, or in root position,
/// as above a pedal, or the two chords of a dominant whose root is silent.
fn is_named_alike(a: &Label, b: &Label) -> bool {
    let is_same = a.chord() == b.chord() && (a.inversion == b.inversion || a.inversion == 0);
    is_same || is_dominant_pair(a, b)
}

/// Reports whether a verdict may ask for `run` next to a chord whatever its length, besides that some label stands there:
/// a run that may be named alike, and next to a six-four a dominant that it may resolve to.
fn is_asked_next((_, label): (Chord, Label), run: &Run) -> bool {
    let is_on_bass = pitch_class(run.label.root) == pitch_class(label.bass());
    is_named_alike(run.label, &label) || label.inversion == 2 && run.label.inversion == 0 && is_on_bass
}

/// Returns the one of `all` with the label, empty or not, which is added, with no answers, where there is none.
fn named_as<'n>(
    all: &'n mut Vec<Named>,
    (label, is_empty): (Label, bool),
    first: Exit,
    questions: &[Question],
) -> &'n mut Named {
    let found = all.iter().position(|named| (named.label, named.is_empty) == (label, is_empty));
    let index = found.unwrap_or_else(|| {
        all.push(Named { label, is_empty, first, answers: vec![None; questions.len()] });
        all.len() - 1
    });
    &mut all[index]
}
