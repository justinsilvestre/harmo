//! The main line: for each moment the reading ranked first among those offered there (`offers::order`), once settled, and
//! until then the one ranked first at the time. It gives an output one chord and key to print at each place, beside the other
//! readings offered. It is no interpretation of the whole piece that a state holds, and not the one correct analysis: the
//! readings ranked first at two moments may come from interpretations that differ, and each is only the likeliest by the
//! comparisons.
//!
//! It is read from three lists for each slice, each from states held later: those held after the slice itself, at the offer
//! lag, and at the settled lag. So it changes only as a list becomes known, and what it gives at a slice reads nothing that a
//! listener has not heard by then. The first list is read before the notes after the slice show which of its notes belong to
//! the chord, so by it the chord before goes on for as long as it is offered at all.

pub mod events;

use super::config::OfferConfig;
use super::offer::pool::OfferPool;
use super::offered::by_states::Given;
use super::offered::holders::offered_given;
use super::order::tied_groups;
use crate::engine::bass::Bass;
use crate::engine::model::{ChordSegment, Function, KeyHypothesisId, KeySegment};
use crate::engine::path::SegmentReading;
use crate::engine::search::Analysis;
use crate::heard::{Heard, lagged_slice};
use crate::score::slicing::Slice;
use crate::theory::label::Label;
use std::ops::Range;

/// A chord of the main line: a run of slices with one reading.
#[derive(Clone, Debug)]
pub struct LineChord {
    /// Its reading, with the first hypothesis it is offered from at its first slice.
    pub span: SegmentReading,
    /// The same as the event readers read it.
    pub segment: KeySegment,
}

/// A reading ranked first at a slice.
#[derive(Clone, Copy)]
struct First {
    label: Label,
    segment: KeySegment,
    hypothesis: KeyHypothesisId,
}

/// What the main line takes from the readings offered at one slice.
#[derive(Default)]
struct Choice {
    /// The reading listed first, if any is offered.
    first: Option<First>,
    /// The readings that go on where the line is in one of them already.
    going_on: Vec<Label>,
}

/// What the main line takes at each slice, by the states held some time after it.
struct Report {
    /// How long after each slice the states are held, in quarter notes.
    lag: f64,
    /// For each slice, the slice whose states the list is read from.
    known: Vec<usize>,
    choices: Vec<Choice>,
}

/// The main line of a piece, as it stands after each slice.
pub struct MainLine<'a> {
    slices: &'a [Slice],
    /// The lists read later first: once settled, at the time, and after the slice itself.
    reports: [Report; 3],
    whole: Vec<LineChord>,
}

impl<'a> MainLine<'a> {
    pub fn of(analysis: &Analysis, slices: &'a [Slice], config: &OfferConfig) -> MainLine<'a> {
        let report = |lag| Report::read(analysis, slices, &OfferConfig { offer_lag: lag, ..config.clone() });
        let reports = [config.settled_lag, config.offer_lag, 0.0].map(report);
        let whole = line_of(slices, &reports[0].choices);
        MainLine { slices, reports, whole }
    }

    /// The main line once the whole piece has been heard.
    pub fn whole(&self) -> &[LineChord] {
        &self.whole
    }

    /// The reading listed first for each slice by the states held `lag` quarter notes after it, where the line is read from that
    /// list.
    pub fn listed_first(&self, lag: f64) -> Option<Vec<Option<Label>>> {
        let report = self.reports.iter().find(|report| report.lag == lag)?;
        Some(report.choices.iter().map(|choice| choice.first.map(|first| first.label)).collect())
    }

    /// The main line as it stands after slice `at`: each slice by the latest list known by then.
    pub fn after(&self, at: usize) -> Vec<LineChord> {
        let settled = self.reports[0].known[..=at].partition_point(|&known| known <= at);
        let begun = self.whole.partition_point(|chord| chord.span.slices.0 < settled);
        let mut line = self.whole[..begun].to_vec();
        if let Some(last) = line.last_mut().filter(|last| last.span.slices.1 > settled) {
            last.end_at(settled, self.slices);
        }
        (settled..=at).for_each(|slice| extend(&mut line, slice, self.latest(slice, at), self.slices));
        line
    }

    /// What the line takes at `slice` from the latest list known after slice `at`, which is `slice` or a later one.
    fn latest(&self, slice: usize, at: usize) -> &Choice {
        let known = self.reports.iter().find(|report| report.known[slice] <= at);
        &known.expect("the first list is read from the slice's own states").choices[slice]
    }
}

/// Returns the main line once the whole piece has been heard, where how it stood before is not asked.
pub fn main_line(analysis: &Analysis, slices: &[Slice], config: &OfferConfig) -> Vec<LineChord> {
    line_of(slices, &Report::read(analysis, slices, &config.settled()).choices)
}

/// The spans of a line, as the readers of labels read them.
pub fn spans_of(line: &[LineChord]) -> Vec<SegmentReading> {
    line.iter().map(|chord| chord.span.clone()).collect()
}

/// The segments of a line, as the cadence detector reads them.
pub fn segments_of(line: &[LineChord]) -> Vec<KeySegment> {
    line.iter().map(|chord| chord.segment).collect()
}

impl Report {
    fn read(analysis: &Analysis, slices: &[Slice], config: &OfferConfig) -> Report {
        let at = 0..slices.len();
        let choice = |at| Choice::at(&Heard::at(analysis, slices, at, config.offer_lag), config);
        Report {
            lag: config.offer_lag,
            known: at.clone().map(|at| lagged_slice(slices, at, config.offer_lag)).collect(),
            choices: at.map(choice).collect(),
        }
    }
}

impl Choice {
    /// The reading ranked first at the moment heard goes on, or one that shares its rank; at the slice itself, any offered does.
    fn at(heard: &Heard, config: &OfferConfig) -> Choice {
        let Some(pool) = OfferPool::for_offers(heard, config) else { return Choice::default() };
        let given = offered_given(heard, &pool, config);
        let mut going_on: Vec<Label> = given.iter().map(Given::label).collect();
        if config.offer_lag > 0.0 {
            going_on
                .truncate(tied_groups(heard, &going_on, config).iter().filter(|&&rank| rank == 0).count());
        }
        Choice { first: given.first().map(|given| First::of(heard, given)), going_on }
    }
}

impl First {
    fn of(heard: &Heard, given: &Given) -> First {
        let (label, hypothesis) = (given.label(), given.first());
        First { label, segment: segment_named(heard.segment(hypothesis), &label), hypothesis }
    }
}

/// The segment that a reading offered is read from, named as the reading names it: another answer to an open question names
/// the chord in another key than its giver does.
fn segment_named(segment: KeySegment, label: &Label) -> KeySegment {
    if segment.label() == *label {
        return segment;
    }
    let heard = &segment.heard;
    let midi = heard.bass.note.map_or(0, |(midi, _)| midi);
    let bass = Bass { note: Some((midi, label.bass())), ..heard.bass };
    let function = Function { key: label.key, tonicized: label.tonicized, ..segment.function };
    KeySegment { heard: ChordSegment { chord: label.chord(), bass, ..*heard }, function }
}

fn line_of(slices: &[Slice], choices: &[Choice]) -> Vec<LineChord> {
    let mut line = Vec::new();
    choices.iter().enumerate().for_each(|(at, choice)| extend(&mut line, at, choice, slices));
    line
}

/// Adds a slice to a line: to the chord before, where its reading goes on or nothing is offered, or as a new chord.
fn extend(line: &mut Vec<LineChord>, at: usize, Choice { first, going_on }: &Choice, slices: &[Slice]) {
    let goes_on = |last: &LineChord| first.is_none() || going_on.contains(&last.span.label);
    if let Some(last) = line.last_mut().filter(|last| goes_on(last)) {
        last.end_at(at + 1, slices);
    } else if let Some(first) = first {
        line.push(LineChord::begun(first, at, slices));
    }
}

impl LineChord {
    fn begun(first: &First, at: usize, slices: &[Slice]) -> LineChord {
        let mut segment = first.segment;
        segment.heard.start = at as u32;
        let start = slices[at].start;
        let (reading, label) = (segment.reading(), first.label);
        let span = SegmentReading {
            slices: (at, at),
            start,
            end: start,
            reading,
            label,
            hypothesis: first.hypothesis,
        };
        let mut chord = LineChord { span, segment };
        chord.end_at(at + 1, slices);
        chord
    }

    /// Lets the chord last up to the slice before `end`.
    fn end_at(&mut self, end: usize, slices: &[Slice]) {
        self.span.slices.1 = end;
        let sounding: Range<usize> = self.span.slices.0..end;
        self.span.end = slices[end - 1].start + slices[end - 1].duration;
        self.segment.heard.duration = slices[sounding].iter().map(|slice| slice.duration).sum();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_layers::slice_of;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn triad(root: &str) -> Label {
        let root = tpc_from_name(root).unwrap();
        Label::new(Key::new(0, Mode::Major), None, Chord::new(root, Quality::Major), root)
    }

    /// What a line takes where `first` is listed first and `others` share its rank.
    fn choice(first: &str, others: &[&str]) -> Choice {
        let label = triad(first);
        let heard = ChordSegment {
            chord: label.chord(),
            start: 0,
            duration: 0.0,
            members_heard: 0,
            bass: Bass::default(),
            held_bass: None,
            listening: Default::default(),
        };
        let segment = KeySegment { heard, function: Function::diatonic(label.key) };
        let going_on = std::iter::once(&first).chain(others).map(|root| triad(root)).collect();
        Choice { first: Some(First { label, segment, hypothesis: KeyHypothesisId::NONE }), going_on }
    }

    /// The slice at which each chord of the line begins, with its root, where each choice is that of one slice.
    fn begun(choices: &[Choice]) -> Vec<(usize, Label)> {
        let slices: Vec<Slice> = (0..choices.len()).map(|at| slice_of(at as f64, &[("C", 60)])).collect();
        line_of(&slices, choices).iter().map(|chord| (chord.span.slices.0, chord.span.label)).collect()
    }

    #[test]
    fn a_chord_goes_on_where_its_reading_shares_the_first_rank() {
        assert_eq!(begun(&[choice("C", &[]), choice("G", &["C"])]), [(0, triad("C"))]);
    }

    #[test]
    fn a_new_chord_begins_where_another_reading_alone_is_ranked_first() {
        assert_eq!(begun(&[choice("C", &[]), choice("G", &[])]), [(0, triad("C")), (1, triad("G"))]);
    }

    #[test]
    fn a_slice_for_which_nothing_is_offered_goes_with_the_chord_before() {
        assert_eq!(begun(&[choice("C", &[]), Choice::default()]), [(0, triad("C"))]);
    }

    #[test]
    fn the_line_begins_where_a_reading_is_first_offered() {
        assert_eq!(begun(&[Choice::default(), choice("C", &[])]), [(1, triad("C"))]);
    }
}
