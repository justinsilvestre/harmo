//! The history told of a reading offered. Histories that leave one state are one, and which of them the search stored
//! decides nothing (docs/design/listener-state.md, principle 5), so what `harmo explain` tells of the past of a reading
//! cannot be read from the history stored. It is read from the one whose keys best account for the music heard, by the key
//! model that orders the readings (`order::KeyTerms`): "we prefer to remain in the key we are in, unless there is strong
//! and persistent evidence to the contrary" (Temperley 2001, p. 188), and whose chords best account for the notes
//! (`chord_terms`). The key held, the key before it, the cadences and
//! phrase endings and the goal awaited are all read from that one history, as far as the notes bear them out (`past`). Where the reading's chord began is told from all of
//! them (`chord_start`). Neither decides anything offered, nor its order.

pub mod chord_terms;
pub mod past;

use super::order::KeyTerms;
use crate::engine::fast_hash::FastHashSet;
use crate::engine::finding::Finding;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::rule::Citation;
use crate::heard::Heard;
use crate::readers::ReaderRule;
use crate::rules::sources::TEMPERLEY_2001;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::label::Label;
use chord_terms::ChordTerms;
use past::Past;

/// For each stored hypothesis, the likeliest of the histories that left its state. A hypothesis's history depends on
/// nothing heard after it.
pub struct LikeliestHistories {
    steps: Vec<Step>,
}

#[derive(Clone, Copy)]
struct Step {
    /// The log probability of the history's keys and chords and of the music heard in them.
    fit: f64,
    /// The hypothesis before, at the slice before.
    before: KeyHypothesisId,
}

impl LikeliestHistories {
    /// Finds them for every hypothesis stored in the music heard.
    pub fn of(heard: &Heard) -> LikeliestHistories {
        let terms = KeyTerms::of(heard.slices());
        let mut chords = ChordTerms::of(heard.slices());
        let mut steps: Vec<Step> = Vec::new();
        for at in 0..heard.slices().len() {
            for id in steps.len() as u32..heard.first_stored_after(at) {
                let hypothesis = KeyHypothesisId::new(id);
                let segment = heard.segment(hypothesis);
                let key = segment.function.key;
                let (begun, held) = (chords.beginning(at, &segment), chords.going_on(at, &segment));
                let after = |before: KeyHypothesisId| {
                    if before == KeyHypothesisId::NONE {
                        return Step { fit: begun, before };
                    }
                    let is_held = heard.segment(before).function.key == key;
                    let change = if is_held { 0.0 } else { KeyTerms::change() };
                    let chord = if goes_on(heard, before, hypothesis) { held } else { begun };
                    Step { fit: steps[before.0 as usize].fit + change + chord, before }
                };
                let ways = histories_before(heard, hypothesis).map(after);
                let likeliest = ways.reduce(|a, b| if b.fit > a.fit { b } else { a }).expect("a history");
                steps.push(Step { fit: likeliest.fit + terms.at(at, key), ..likeliest });
            }
        }
        LikeliestHistories { steps }
    }

    fn fit(&self, hypothesis: KeyHypothesisId) -> f64 {
        self.steps[hypothesis.0 as usize].fit
    }

    /// The hypotheses of the likeliest history that ends in `last`, from `last` back.
    fn back(&self, last: KeyHypothesisId) -> impl Iterator<Item = KeyHypothesisId> {
        std::iter::successors(Some(last), |h| {
            Some(self.steps[h.0 as usize].before).filter(|&before| before != KeyHypothesisId::NONE)
        })
    }
}

/// The hypotheses, at the slice before, of the histories that left the state of `hypothesis`: its own and its pasts.
pub(super) fn histories_before(
    heard: &Heard,
    hypothesis: KeyHypothesisId,
) -> impl Iterator<Item = KeyHypothesisId> {
    std::iter::once(heard.parent_of(hypothesis)).chain(heard.merged().pasts_of(hypothesis))
}

/// Whether the history that goes from `before` to `after` goes on with the same chord there.
pub(super) fn goes_on(heard: &Heard, before: KeyHypothesisId, after: KeyHypothesisId) -> bool {
    if before == heard.parent_of(after) {
        return heard.previous_of(after) != before;
    }
    let named = |hypothesis| {
        let label = heard.segment(hypothesis).label();
        (label.key, label.tonicized, label.root, label.quality.triad())
    };
    named(before) == named(after)
}

/// The rule by which the start told of a reading's chord is placed (`chord_start`).
pub const CHORD_START: ReaderRule = ReaderRule {
    id: "offer.chord_start",
    summary: "Places the start told of a reading's chord: of the slices at which the interpretations that hold the \
              reading begin its chord, leaving out those at which only the chord before sounds, the one on the strongest \
              beat, the first of any that tie. Where that leaves none, the strongest of them all. It changes nothing that is \
              offered.",
    citations: &[Citation {
        source: TEMPERLEY_2001,
        locator: "pp. 150–151 (the first note of a bar that could belong to the chord before or to the one that follows \
                  goes with the one that follows: \"we prefer to make spans start on strong beats of the meter\"; HPR 2, \
                  \"Prefer chord-spans that start on strong beats of the meter\")",
    }],
};

/// Returns those of `givers`, the hypotheses that a reading is offered from, that hear the moment as the first does.
pub fn alike(heard: &Heard, givers: &[KeyHypothesisId]) -> Vec<KeyHypothesisId> {
    let read = |giver: KeyHypothesisId| heard.reading_at(giver, heard.now());
    let first = read(givers[0]);
    givers.iter().copied().filter(|&giver| read(giver) == first).collect()
}

/// Records where a chord is told to begin.
pub fn start_finding(start: usize) -> Finding {
    Finding { rule: CHORD_START.id, ..Finding::new("start").at(start) }
}

/// An opening of a chord in one or more histories: its slice, and the chords that those histories heard before it.
struct Opened {
    at: usize,
    before: Vec<Chord>,
}

impl Opened {
    /// Whether only a chord before sounds at the opening: one holds every note sounding there, and `chord` does not.
    fn is_too_early(&self, slices: &[Slice], chord: Chord) -> bool {
        let notes = &slices[self.at].notes;
        let holds = |chord: &Chord| notes.iter().all(|note| chord.member_index(note.tpc).is_some());
        !holds(&chord) && self.before.iter().any(holds)
    }
}

/// Returns the slice at which the chord that `givers` hold at the moment is told to begin: of those at which their histories
/// begin it, leaving out any at which only the chord before sounds unless that leaves none, the one on the strongest beat,
/// the first of any that tie. A note that both chords share, on the strong beat, goes with the chord that follows, since "we
/// prefer to make spans start on strong beats of the meter" (Temperley 2001, pp. 150–151).
pub fn chord_start(heard: &Heard, givers: &[KeyHypothesisId]) -> usize {
    chord_start_among(heard, givers, |_| true).expect("a chord held has begun")
}

/// Returns what `chord_start` returns, of the slices that `is_allowed` allows; none where it allows none.
fn chord_start_among(
    heard: &Heard,
    givers: &[KeyHypothesisId],
    is_allowed: impl Fn(usize) -> bool,
) -> Option<usize> {
    let slices = heard.slices();
    let chord = heard.segment(givers[0]).heard.chord;
    let place = |opened: &Opened| {
        let strength = slices[opened.at].metric_level;
        (opened.is_too_early(slices, chord), std::cmp::Reverse(strength), opened.at)
    };
    openings(heard, givers).iter().filter(|opened| is_allowed(opened.at)).map(place).min().map(|best| best.2)
}

/// The openings of the chord that `givers` hold, in every history that left their states.
fn openings(heard: &Heard, givers: &[KeyHypothesisId]) -> Vec<Opened> {
    let mut seen: FastHashSet<KeyHypothesisId> = givers.iter().copied().collect();
    let mut reached: Vec<KeyHypothesisId> = givers.to_vec();
    let mut opened: Vec<Opened> = Vec::new();
    while let Some(hypothesis) = reached.pop() {
        for before in histories_before(heard, hypothesis) {
            let is_first = before == KeyHypothesisId::NONE;
            if !is_first && keeps_chord(heard, before, hypothesis) {
                if seen.insert(before) {
                    reached.push(before);
                }
                continue;
            }
            let at = heard.slice_of(hypothesis);
            let index = opened.iter().position(|opened| opened.at == at).unwrap_or_else(|| {
                opened.push(Opened { at, before: Vec::new() });
                opened.len() - 1
            });
            let chord = (!is_first).then(|| heard.segment(before).heard.chord);
            let known = &mut opened[index].before;
            if let Some(chord) = chord.filter(|chord| !known.contains(chord)) {
                known.push(chord);
            }
        }
    }
    opened
}

/// Whether the chord that `before` holds goes on in `after`, in whatever key it is named and however often it is begun again.
fn keeps_chord(heard: &Heard, before: KeyHypothesisId, after: KeyHypothesisId) -> bool {
    let chord = |hypothesis| {
        let chord = heard.segment(hypothesis).heard.chord;
        (chord.root, chord.quality.triad())
    };
    goes_on(heard, before, after) || chord(before) == chord(after)
}

/// The history told of a reading: its chords, from the first to the reading's own.
pub struct ToldHistory {
    chords: Vec<KeySegment>,
    /// The last hypothesis of each chord.
    lasts: Vec<KeyHypothesisId>,
    /// The slice at which the reading's chord is told to begin (`chord_start`).
    start: usize,
}

impl ToldHistory {
    /// Returns the likeliest history of those that end in one of `givers`, the hypotheses that a reading is offered from.
    pub fn of(heard: &Heard, givers: &[KeyHypothesisId]) -> ToldHistory {
        let histories = heard.shared_pools().likeliest_histories(heard);
        let likeliest = |a: KeyHypothesisId, b| if histories.fit(b) > histories.fit(a) { b } else { a };
        let last = givers.iter().copied().reduce(likeliest).expect("a reading offered has a giver");
        let mut path: Vec<KeyHypothesisId> = histories.back(last).collect();
        path.reverse();
        let runs: Vec<_> = path.chunk_by(|&before, &after| goes_on(heard, before, after)).collect();
        ToldHistory {
            chords: runs.iter().map(|run| chord_of(heard, run)).collect(),
            lasts: runs.iter().map(|run| run[run.len() - 1]).collect(),
            start: chord_start(heard, givers),
        }
    }

    /// The slice at which the reading's chord is told to begin, by every history that holds the reading (`chord_start`).
    pub fn told_start(&self) -> usize {
        self.start
    }

    /// Returns the slice at which the earlier chord that this history begins on slice `at` is told to begin, placed as the
    /// reading's own chord is (`chord_start`), after the chord before it and before the reading's chord. This history may
    /// begin the chord on a weak beat, before its notes sound, where others begin it on the strong beat that states it.
    pub fn told_start_of(&self, heard: &Heard, at: usize) -> usize {
        let start_of = |index: usize| self.chords[index].heard.start as usize;
        let Ok(index) = self.chords.binary_search_by_key(&at, |chord| chord.heard.start as usize) else {
            return at;
        };
        let after = index.checked_sub(1).map(start_of);
        let is_allowed = |start| after.is_none_or(|after| start > after) && start < self.start;
        chord_start_among(heard, &[self.lasts[index]], is_allowed).unwrap_or(at)
    }

    /// The first slice of the reading's chord in this history.
    pub fn chord_start(&self) -> usize {
        self.chords.last().map_or(0, |chord| chord.heard.start as usize)
    }

    /// What the history remembered as the reading's chord arrived; none where that chord is its first.
    pub fn past(&self, heard: &Heard) -> Option<Past> {
        let slices = heard.slices();
        let (last, before) = self.chords.split_last()?;
        let (first, others) = before.split_first()?;
        let nexts = self.chords[2..].iter().map(|chord| chord.heard.start as usize);
        let second = others.first().unwrap_or(last).heard.start as usize;
        let past = Past::opening(first, second, slices);
        Some(others.iter().zip(nexts).fold(past, |past, (chord, next)| past.after(chord, next, slices)))
    }

    /// The first and the last slice of the chord that the history hears at slice `at`.
    pub fn span_at(&self, at: usize) -> Option<(usize, usize)> {
        let start_of = |chord: &KeySegment| chord.heard.start as usize;
        let after = self.chords.partition_point(|chord| start_of(chord) <= at);
        let first = start_of(self.chords.get(after.checked_sub(1)?)?);
        let next = self.chords.get(after).map(start_of)?;
        Some((first, next - 1))
    }

    /// The label the history gives slice `at`.
    pub fn label_at(&self, at: usize) -> Option<Label> {
        let begun = self.chords.partition_point(|chord| chord.heard.start as usize <= at);
        self.chords[..begun].last().map(KeySegment::label)
    }
}

/// The chord that the hypotheses of `run` hold, one for each slice, from the slice of the first.
fn chord_of(heard: &Heard, run: &[KeyHypothesisId]) -> KeySegment {
    let (first, last) = (heard.slice_of(run[0]), run[run.len() - 1]);
    let mut chord = heard.segment(last);
    chord.heard.start = first as u32;
    chord.heard.duration =
        heard.slices()[first..=heard.slice_of(last)].iter().map(|slice| slice.duration).sum();
    chord
}
