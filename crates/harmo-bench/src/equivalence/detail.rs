//! The level-of-detail equivalence: a brief chord that embellishes a chord stated on both sides of it,
//! labelled by one reading and left inside the surrounding chord by the other.
//!
//! Burstein and Straus (2016, pp. 330–331) let an analyst label every chord, passing and neighbor chords
//! included, "or just the underlying harmonies, depending on the level of detail desired".
//! Kostka, Payne and Almén (2023, p. 137) note that some theorists give passing six-four chords
//! no Roman numeral, and Schultz et al. (2018, pp. 67–68) find analysts of the same chorale
//! differing in this way.

use crate::equivalence::pivot::{Around, KeyChanges, shared_change_around};
use crate::equivalence::six_four::cadential_resolutions;
use harmo::pitch::pitch_class;
use harmo::readers::tonicization::tonicized_keys::tonicized_keys;
use harmo::score::frames::LabelRuns;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::{is_same_but_inversion, is_tonic_six_four};
use harmo::theory::pivot::can_pivot;
use std::cell::RefCell;

/// A brief run of labels between two statements of another chord.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Embellishment {
    pub start: usize,
    pub end: usize,
    pub inner: Label,
    /// The labels just before and just after the run, which name the same chord in any inversion.
    pub around: [Label; 2],
}

/// Reports whether `inner` embellishes the chord that `before` and `after` both state:
/// they name the same chord in any inversion and `inner` names another.
/// A tonic chord between two chords on the dominant is left out:
/// a tonic six-four counts against the dominant only as a cadential six-four
/// (Kostka, Payne and Almén 2023, p. 135), which a six-four after V is not,
/// as with the pedal six-four V–(I64)–V;
/// analysts also write that six-four as a root-position tonic over the held dominant.
/// So is a chord followed by a tonic six-four, as in I–ii6–I64: there the six-four may be cadential
/// and the chord before it a pre-dominant rather than an embellishment of the tonic.
/// The brief chord must be a passing or neighbour chord, its bass held or moving by step from the bass before it
/// and to the bass after it: the embellishing chords that may be left unlabelled are those that "involve a
/// passing or neighbor tone in the bass" (Burstein and Straus 2016, p. 330), as against a chord of its own such
/// as the V7 of I–V7–I in root position.
pub fn is_embellishing(inner: &Label, before: &Label, after: &Label) -> bool {
    let is_tonic = inner.root == inner.reference_key().tonic;
    let is_on_dominant = before.root == before.reference_key().tonic + 1;
    is_same_but_inversion(before, after)
        && !is_same_but_inversion(inner, before)
        && !(is_tonic && is_on_dominant)
        && !is_tonic_six_four(after)
        && is_step_or_held(before, inner)
        && is_step_or_held(inner, after)
}

/// Reports whether the bass moves from one label to the next by at most a whole tone, or stays.
pub(crate) fn is_step_or_held(from: &Label, to: &Label) -> bool {
    let interval = (12 + pitch_class(to.bass()) - pitch_class(from.bass())) % 12;
    interval <= 2 || interval >= 10
}

/// Returns, for each run, the run's labels with the labels on either side,
/// when the run embellishes the chord they state, whatever its length.
pub fn embellishments(labels: &[Option<Label>], runs: &LabelRuns) -> Vec<Option<Embellishment>> {
    (0..runs.spans.len()).map(|index| embellishment(labels, runs, index)).collect()
}

fn embellishment(labels: &[Option<Label>], runs: &LabelRuns, index: usize) -> Option<Embellishment> {
    let (start, end) = runs.spans[index];
    let (before, inner, after) = (labels[start.checked_sub(1)?]?, labels[start]?, (*labels.get(end)?)?);
    is_embellishing(&inner, &before, &after).then_some(Embellishment {
        start,
        end,
        inner,
        around: [before, after],
    })
}

/// A sequence of labels judged against an expert's, such as the engine's first-ranked reading, another analyst's
/// labels, or a reading held that gives the moment a reading offered (`offered::contexts`), with its embellishing
/// runs and cadential six-fours found once.
pub struct JudgedReading<'a> {
    /// The labels at each frame of the piece.
    labels: &'a [Option<Label>],
    /// The first frame of the frames the reading is read over; it gives no label outside them.
    offset: usize,
    runs: LabelRuns,
    embellishments: Vec<Option<Embellishment>>,
    resolutions: Vec<Option<usize>>,
    tonicized: Vec<Option<Key>>,
    key_changes: KeyChanges,
    /// Where set, the answers that the reading has given since recording began, in order (`Answer`).
    answers: RefCell<Option<Vec<Answer>>>,
}

/// One thing a verdict reads from a reading, with what the reading answered: each method of `JudgedReading` that
/// tells something of the reading at a frame records one. A verdict on a label at a frame depends on the reading
/// only through these answers, so another reading that gives the same answers to the same questions gets the same
/// verdict (`JudgedReading::answers_alike`).
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Label(usize, Option<Label>),
    Span(usize, (usize, usize)),
    Tonicized(usize, Option<Key>),
    Resolution(usize, Option<usize>),
    Embellishment(usize, Option<Embellishment>),
    TonicizedNear(Key, (usize, usize, usize), bool),
    KeyAreas(usize, Around),
    CommonRun(PivotGap, bool),
}

use crate::equivalence::pivot::PivotGap;

impl<'a> JudgedReading<'a> {
    pub fn new(labels: &'a [Option<Label>]) -> JudgedReading<'a> {
        JudgedReading::within(labels, (0, labels.len()))
    }

    /// Returns the reading that gives `labels` from frame `low` up to `high`, and none elsewhere: only the frames
    /// it covers are read, so that a reading of a few bars is judged in time whatever the length of the piece.
    pub fn within(labels: &'a [Option<Label>], (low, high): (usize, usize)) -> JudgedReading<'a> {
        let part = &labels[low..high];
        let runs = LabelRuns::new(part);
        let shift = |e: Embellishment| Embellishment { start: e.start + low, end: e.end + low, ..e };
        let embellishments = embellishments(part, &runs).into_iter().map(|e| e.map(shift)).collect();
        let resolutions =
            cadential_resolutions(part, &runs).into_iter().map(|r| r.map(|r| r + low)).collect();
        let tonicized = tonicized_keys(part, &runs);
        let key_changes = KeyChanges::within(part, (low, labels.len()));
        let answers = RefCell::new(None);
        JudgedReading {
            labels,
            offset: low,
            runs,
            embellishments,
            resolutions,
            tonicized,
            key_changes,
            answers,
        }
    }

    /// Records each answer the reading gives from now on, forgetting those recorded before.
    pub fn record(&self) {
        *self.answers.borrow_mut() = Some(Vec::new());
    }

    /// Returns the answers recorded since `record`, each once, and records no more: in the order in which they are best
    /// compared with another reading's (`answers_alike`). The run that the frame lies in comes first, since it tells most
    /// readings apart, and the answers that read a stretch of labels last, as they take longest.
    pub fn recorded(&self) -> Vec<Answer> {
        let mut answers: Vec<Answer> = Vec::new();
        for answer in self.answers.borrow_mut().take().unwrap_or_default() {
            if !answers.contains(&answer) {
                answers.push(answer);
            }
        }
        answers.sort_by_key(|answer| match answer {
            Answer::Span(..) => 0,
            Answer::TonicizedNear(..) | Answer::CommonRun(..) => 2,
            _ => 1,
        });
        answers
    }

    /// Reports whether the reading gives each of `answers` as it was given: then whatever read them, and nothing else
    /// of a reading, reads the same from this one.
    pub fn answers_alike(&self, answers: &[Answer]) -> bool {
        answers.iter().all(|answer| {
            *answer
                == match *answer {
                    Answer::Label(frame, _) => {
                        Answer::Label(frame, self.labels.get(frame).copied().flatten())
                    }
                    Answer::Span(frame, _) => Answer::Span(frame, self.span_of(frame)),
                    Answer::Tonicized(frame, _) => {
                        Answer::Tonicized(frame, self.tonicized[self.run_of(frame)])
                    }
                    Answer::Resolution(frame, _) => {
                        Answer::Resolution(frame, self.resolutions[self.run_of(frame)])
                    }
                    Answer::Embellishment(frame, _) => {
                        Answer::Embellishment(frame, self.embellishments[self.run_of(frame)])
                    }
                    Answer::TonicizedNear(key, span, _) => {
                        Answer::TonicizedNear(key, span, is_tonicized_near(self.labels, key, span))
                    }
                    Answer::KeyAreas(frame, _) => Answer::KeyAreas(frame, self.key_changes.around(frame)),
                    Answer::CommonRun(gap, _) => Answer::CommonRun(gap, gap.is_common_run([self.labels])),
                }
        })
    }

    fn answer<T>(&self, value: T, answer: impl FnOnce(&T) -> Answer) -> T {
        if let Some(answers) = self.answers.borrow_mut().as_mut() {
            answers.push(answer(&value));
        }
        value
    }

    /// Returns the reading's label at the frame, if it gives one.
    pub fn label_at(&self, frame: usize) -> Option<Label> {
        self.answer(self.labels.get(frame).copied().flatten(), |&label| Answer::Label(frame, label))
    }

    fn span_of(&self, frame: usize) -> (usize, usize) {
        let (start, end) = self.runs.spans[self.run_of(frame)];
        (start + self.offset, end + self.offset)
    }

    /// The index of the run that the frame lies in.
    fn run_of(&self, frame: usize) -> usize {
        self.runs.of[frame - self.offset] as usize
    }

    /// Returns the run of equal labels that the frame lies in, as (first frame, one past the last).
    pub fn span_at(&self, frame: usize) -> (usize, usize) {
        self.answer(self.span_of(frame), |&span| Answer::Span(frame, span))
    }

    /// Reports whether the reading's label at the frame is written relative to `key` while the reading stays in
    /// its own key (see `tonicized_keys`).
    pub fn tonicizes_at(&self, frame: usize, key: Key) -> bool {
        let tonicized = self.tonicized[self.run_of(frame)];
        self.answer(tonicized, |&tonicized| Answer::Tonicized(frame, tonicized)) == Some(key)
    }

    /// Returns the frame where the cadential six-four that the frame lies in resolves to the dominant,
    /// if the frame lies in one.
    pub fn cadential_resolution_at(&self, frame: usize) -> Option<usize> {
        self.answer(self.resolutions[self.run_of(frame)], |&resolution| Answer::Resolution(frame, resolution))
    }

    /// Returns the embellishing run that the frame lies in, if it lasts at most `limit` frames.
    pub fn embellishments_at(&self, frame: usize, limit: usize) -> Vec<Embellishment> {
        let found = self.embellishments[self.run_of(frame)];
        let found = self.answer(found, |&found| Answer::Embellishment(frame, found));
        found.into_iter().filter(|e| e.end - e.start <= limit).collect()
    }

    /// Reports whether some label of the reading from `before` frames before the frame to `after` frames after it,
    /// read in another key, applies its chord to the tonic of `key`.
    pub fn tonicizes_near(&self, key: Key, span: (usize, usize, usize)) -> bool {
        self.answer(is_tonicized_near(self.labels, key, span), |&near| Answer::TonicizedNear(key, span, near))
    }

    /// Returns whether the reading and the expert make the same change of key, one before the frame and the other
    /// after it, at most `limit` frames apart, with only chords common to both keys between the two changes in
    /// both (`shared_change`).
    pub fn shares_change(&self, expert: (&KeyChanges, &[Option<Label>]), frame: usize, limit: usize) -> bool {
        let around = self.answer(self.key_changes.around(frame), |&around| Answer::KeyAreas(frame, around));
        let gap = shared_change_around(expert.0.around(frame), around);
        let is_common = |g: PivotGap| {
            let common = g.is_common_run([self.labels]);
            g.is_common_run([expert.1]) && self.answer(common, |&common| Answer::CommonRun(g, common))
        };
        gap.is_some_and(|g| g.frames() <= limit && is_common(g))
    }
}

/// Reports whether some label within the span, read in another key, applies its chord to the tonic of `key`.
fn is_tonicized_near(
    labels: &[Option<Label>],
    key: Key,
    (frame, before, after): (usize, usize, usize),
) -> bool {
    let end = (frame + after + 1).min(labels.len());
    labels[frame.saturating_sub(before)..end].iter().flatten().any(|l| applies_to(l, key))
}

/// Reports whether the labels hear the frame itself within a passage that tonicizes `key`: some label within the span, read
/// in another key, applies its chord to the tonic of `key`, and every label from the frame up to it stays in the key of the
/// frame's and names a chord common to that key and to `key`.
pub fn is_tonicized_around(
    labels: &[Option<Label>],
    key: Key,
    (frame, before, after): (usize, usize, usize),
) -> bool {
    let Some(home) = labels.get(frame).copied().flatten().map(|label| label.key) else { return false };
    // Whether the label at a frame ends the search, and how.
    let found = |at: usize| match &labels[at] {
        Some(label) if applies_to(label, key) => Some(true),
        Some(label) if label.key == home && can_pivot(label.chord(), home, key) => None,
        _ => Some(false),
    };
    let end = (frame + after + 1).min(labels.len());
    (frame..end).find_map(found) == Some(true)
        || (frame.saturating_sub(before)..=frame).rev().find_map(found) == Some(true)
}

/// Reports whether the label, read in another key, applies its chord to the tonic of `key`.
fn applies_to(label: &Label, key: Key) -> bool {
    label.key != key && label.tonicized.is_some_and(|t| t.tonic == key.tonic)
}

/// Reports whether the notes sounding over an embellishing chord's frames belong to it
/// at least as much as to the chord it embellishes (`sounding` holds one bit per pitch class).
pub fn is_supported(inner: &Label, surrounding: &Label, sounding: &[u16]) -> bool {
    let tones = |label: &Label| {
        label.chord().members().fold(0u16, |mask, m| mask | 1 << harmo::pitch::pitch_class(m))
    };
    let shared = |tones: u16| sounding.iter().map(|&mask| (mask & tones).count_ones()).sum::<u32>();
    shared(tones(inner)) >= shared(tones(surrounding))
}
