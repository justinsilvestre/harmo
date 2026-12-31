//! The chords of the analysis document that decorate another chord, which goes on beneath them.
//!
//! They are read from the readings ranked first at each slice once settled, as they follow one another. Neither the readings
//! offered nor their order depend on them.

use super::cadences::CadenceContext;
use super::offered::moments::{HeardThere, OfferedMoment, offered_moments};
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::main_line::MainLine;
use crate::readers::Finding;
use crate::readers::beneath::{ChordHeard, Decoration, How, decorations};
use crate::score::model::Score;
use crate::score::slicing::Slice;
use crate::theory::label::Label;
use serde::Serialize;

/// A chord that decorates another.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct BeneathOutput {
    /// The first slice of the decorating chord, and one past its last.
    pub slices: (usize, usize),
    /// When the decorating chord begins and ends, in quarter notes.
    pub start: f64,
    pub end: f64,
    pub measure: String,
    pub reading: NamedReading,
    /// The chord that goes on beneath it, as it stands where it decided, and when it begins there.
    pub main: NamedReading,
    pub main_start: f64,
    pub how: How,
    /// Whether the chord is a dominant that can as well be heard to go to the main chord by work of its own.
    pub resolves: bool,
    /// The relation in a sentence.
    pub says: String,
    /// The slice whose states show it: the last that begins within the settled lag of the chord that shows it.
    pub beam_slice: usize,
    /// The last slice that must have been heard before this can be said, and when that slice ends.
    pub given_slice: usize,
    pub given_at: f64,
    pub trace: Vec<Finding>,
}

impl BeneathOutput {
    pub fn covers(&self, slice: usize) -> bool {
        (self.slices.0..self.slices.1).contains(&slice)
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct NamedReading {
    pub key: String,
    pub figure: String,
}

impl NamedReading {
    pub(super) fn of(label: &Label) -> NamedReading {
        NamedReading { key: label.key.name(), figure: label.figure() }
    }
}

fn sentence(decorating: &Label, main: &Label, found: &Decoration) -> String {
    let same_key =
        if decorating.key == main.key { String::new() } else { format!(" in {}", decorating.key.name()) };
    let (figure, main_figure, how) = (decorating.figure(), main.figure(), found.how.in_words());
    let key = main.key.name();
    let beneath = format!("decorates {main_figure} in {key}, which goes on beneath it");
    if found.how == How::BetweenStatements {
        return format!(
            "{figure}{same_key} has work of its own from one chord to the next, and over a longer span it {beneath}: \
             the music comes back to that chord afterwards, and nothing takes its place before."
        );
    }
    if found.resolves {
        return format!(
            "{figure}{same_key} {beneath}: it is {how}. It can as well be heard as a dominant with work of its own, which \
             resolves to {main_figure}."
        );
    }
    format!("{figure}{same_key} only {beneath}: it is {how}.")
}

/// Lists the chords of a score that decorate another, where the rest of the document isn't wanted.
pub fn beneath_of(
    score: &Score,
    (analysis, slices): (&Analysis, &[Slice]),
    config: &OfferConfig,
) -> Vec<BeneathOutput> {
    let line = MainLine::of(analysis, slices, config);
    let context = CadenceContext { score, slices, analysis, config, line: &line };
    beneath_output(&context, &offered_moments(&context))
}

/// A chord of the readings ranked first, with the slices it covers.
pub(super) struct Heading {
    pub slices: (usize, usize),
    pub chord: ChordHeard,
}

/// Lists the chords that decorate another, in time order.
pub fn beneath_output(context: &CadenceContext, offered: &[OfferedMoment]) -> Vec<BeneathOutput> {
    let line = ranked_first(context.slices, offered);
    let chords: Vec<ChordHeard> = line.iter().map(|heading| heading.chord.clone()).collect();
    decorations(&chords).iter().map(|found| describe(context, &line, found)).collect()
}

fn describe(context: &CadenceContext, line: &[Heading], found: &Decoration) -> BeneathOutput {
    let (decorating, main) = (&line[found.chord], &line[found.main].chord);
    let lag = context.config.settled_lag;
    let music_over = context.slices.len() - 1;
    let known_at = line.get(found.known_by).map_or(music_over, |heading| heading.slices.0);
    let known = Heard::at(context.analysis, context.slices, known_at, lag);
    let measure = context.slices[decorating.slices.0].measure;
    BeneathOutput {
        slices: decorating.slices,
        start: decorating.chord.start,
        end: decorating.chord.end,
        measure: context.score.measures[measure].number.clone(),
        reading: NamedReading::of(&decorating.chord.label),
        main: NamedReading::of(&main.label),
        main_start: main.start,
        how: found.how,
        resolves: found.resolves,
        says: sentence(&decorating.chord.label, &main.label, found),
        beam_slice: known.last(),
        given_slice: known.given_through(),
        given_at: known.given_at(),
        trace: found.found.clone(),
    }
}

/// Joins the readings ranked first into chords. Where several share the first rank, the one that goes on from the slice
/// before is taken, or else the first of them. A slice that offers no reading ends the chord before it.
pub(super) fn ranked_first(slices: &[Slice], offered: &[OfferedMoment]) -> Vec<Heading> {
    let mut line: Vec<Heading> = Vec::new();
    for moment in offered {
        let at = moment.at.slice;
        let is_first = |reading: &&HeardThere| reading.hearer.rank == 1;
        let goes_on = |reading: &HeardThere| {
            line.last().is_some_and(|last| last.slices.1 == at && last.chord.label == reading.label)
        };
        let mut firsts = moment.readings.iter().filter(is_first);
        let held = firsts.clone().find(|reading| goes_on(reading));
        let is_held = held.is_some();
        let Some(reading) = held.or_else(|| firsts.next()) else { continue };
        let is_ending = reading.ends_phrase || !reading.cadences.is_empty();
        match line.last_mut().filter(|_| is_held) {
            Some(last) => {
                last.slices.1 = at + 1;
                last.chord.end = slices[at].end();
                last.chord.is_ending |= is_ending;
            }
            None => line.push(Heading {
                slices: (at, at + 1),
                chord: ChordHeard {
                    label: reading.label,
                    start: slices[at].start,
                    end: slices[at].end(),
                    level: slices[at].metric_level,
                    is_ending,
                },
            }),
        }
    }
    line
}
