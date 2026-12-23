//! The history told of a reading offered. Histories that leave one state are one, and which of them the search stored
//! decides nothing (docs/design/listener-state.md, principle 5), so what `harmo explain` tells of the past of a reading
//! cannot be read from the history stored. It is read from the one whose keys best account for the music heard, by the key
//! model that orders the readings (`order::KeyTerms`): "we prefer to remain in the key we are in, unless there is strong
//! and persistent evidence to the contrary" (Temperley 2001, p. 188). The key held, the key before it, the cadences and
//! phrase endings and the goal awaited are all read from that one history. Where the reading's chord began is told from all of
//! them (`chord_start`). Neither decides anything offered, nor its order.

use super::order::KeyTerms;
use crate::engine::fast_hash::FastHashSet;
use crate::engine::finding::{Bears, Finding};
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::rule::Citation;
use crate::heard::Heard;
use crate::memory::key::KeyMemory;
use crate::readers::ReaderRule;
use crate::rules::sources::TEMPERLEY_2001;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::label::Label;

/// For each stored hypothesis, the likeliest of the histories that left its state. A hypothesis's history depends on
/// nothing heard after it.
pub struct LikeliestHistories {
    steps: Vec<Step>,
}

#[derive(Clone, Copy)]
struct Step {
    /// The log probability of the history's keys and of the music heard in them.
    fit: f64,
    /// The hypothesis before, at the slice before.
    before: KeyHypothesisId,
}

impl LikeliestHistories {
    /// Finds them for every hypothesis stored in the music heard.
    pub fn of(heard: &Heard) -> LikeliestHistories {
        let terms = KeyTerms::of(heard.slices());
        let mut steps: Vec<Step> = Vec::new();
        for at in 0..heard.slices().len() {
            for id in steps.len() as u32..heard.first_stored_after(at) {
                let hypothesis = KeyHypothesisId::new(id);
                let key = heard.segment(hypothesis).function.key;
                let after = |before: KeyHypothesisId| {
                    if before == KeyHypothesisId::NONE {
                        return Step { fit: 0.0, before };
                    }
                    let is_held = heard.segment(before).function.key == key;
                    let change = if is_held { 0.0 } else { KeyTerms::change() };
                    Step { fit: steps[before.0 as usize].fit + change, before }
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
fn histories_before(heard: &Heard, hypothesis: KeyHypothesisId) -> impl Iterator<Item = KeyHypothesisId> {
    std::iter::once(heard.parent_of(hypothesis)).chain(heard.merged().pasts_of(hypothesis))
}

/// Whether the history that goes from `before` to `after` goes on with the same chord there.
fn goes_on(heard: &Heard, before: KeyHypothesisId, after: KeyHypothesisId) -> bool {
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
              beat, the first of any that tie. Where that leaves none, the strongest beat up to the first note foreign \
              to the chord before. It changes nothing that is offered.",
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

/// Where a chord is told to begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChordStart {
    pub slice: usize,
    /// Whether one of the reading's histories begins the chord there; where none does, the metre alone places it.
    pub is_held: bool,
}

impl ChordStart {
    pub fn finding(self) -> Finding {
        let placed_by =
            if self.is_held { "begun_there_in_an_interpretation" } else { "placed_by_the_meter_alone" };
        let finding = Finding::new("start").at(self.slice).condition(placed_by, Bears::Neither);
        Finding { rule: CHORD_START.id, ..finding }
    }
}

/// An opening of a chord in one or more histories: its slice, and the chords that those histories heard before it.
struct Opened {
    at: usize,
    before: Vec<Chord>,
}

impl Opened {
    /// The chords before that hold every note sounding at the opening, where `chord` does not: they still sound there.
    fn still_sounding(&self, slices: &[Slice], chord: Chord) -> Vec<Chord> {
        let notes = &slices[self.at].notes;
        let holds = |chord: &Chord| notes.iter().all(|note| chord.member_index(note.tpc).is_some());
        if notes.is_empty() || holds(&chord) {
            return Vec::new();
        }
        self.before.iter().copied().filter(holds).collect()
    }
}

/// Returns where the chord that `givers` hold at the moment is told to begin: of the slices at which their histories
/// begin it, leaving out those at which only the chord before sounds, the one on the strongest beat, the first of any
/// that tie. Where that leaves none, the strongest beat from the first of them up to the first note foreign to the chord
/// before: a note that both chords share, on the strong beat, goes with the chord that follows, since "we prefer to make
/// spans start on strong beats of the meter" (Temperley 2001, pp. 150–151).
pub fn chord_start(heard: &Heard, givers: &[KeyHypothesisId]) -> ChordStart {
    let slices = heard.slices();
    let chord = heard.segment(givers[0]).heard.chord;
    let opened = openings(heard, givers);
    let strongest = |starts: &mut dyn Iterator<Item = usize>| {
        starts.min_by_key(|&at| (std::cmp::Reverse(slices[at].metric_level), at))
    };
    let sounds = |opened: &&Opened| opened.still_sounding(slices, chord).is_empty();
    if let Some(slice) = strongest(&mut opened.iter().filter(sounds).map(|opened| opened.at)) {
        return ChordStart { slice, is_held: true };
    }
    let first = opened.iter().min_by_key(|opened| opened.at).expect("a chord held has begun");
    let before = first.still_sounding(slices, chord);
    let is_foreign = |&at: &usize| {
        let holds =
            |chord: &Chord| slices[at].notes.iter().all(|note| chord.member_index(note.tpc).is_some());
        !before.iter().any(holds)
    };
    let foreign = (first.at..=heard.now()).find(is_foreign).unwrap_or(heard.now());
    let slice = strongest(&mut (first.at..=foreign)).expect("the first of them");
    ChordStart { slice, is_held: slice == first.at }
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
}

impl ToldHistory {
    /// Returns the likeliest history of those that end in one of `givers`, the hypotheses that a reading is offered from.
    pub fn of(heard: &Heard, givers: &[KeyHypothesisId]) -> ToldHistory {
        let histories = heard.shared_pools().likeliest_histories(heard);
        let likeliest = |a: KeyHypothesisId, b| if histories.fit(b) > histories.fit(a) { b } else { a };
        let last = givers.iter().copied().reduce(likeliest).expect("a reading offered has a giver");
        let mut path: Vec<KeyHypothesisId> = histories.back(last).collect();
        path.reverse();
        let runs = path.chunk_by(|&before, &after| goes_on(heard, before, after));
        ToldHistory { chords: runs.map(|run| chord_of(heard, run)).collect() }
    }

    /// The first slice of the reading's chord in this history.
    pub fn chord_start(&self) -> usize {
        self.chords.last().map_or(0, |chord| chord.heard.start as usize)
    }

    /// What the history remembered as the reading's chord arrived; none where that chord is its first.
    pub fn remembered(&self, heard: &Heard) -> Option<KeyMemory> {
        let slices = heard.slices();
        let (_, before) = self.chords.split_last()?;
        let (first, others) = before.split_first()?;
        let closed = |memory: KeyMemory, chord: &KeySegment| {
            memory.entering(chord.function.key, chord.heard.start).after(chord, slices)
        };
        Some(others.iter().fold(KeyMemory::opening(first).after(first, slices), closed))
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
