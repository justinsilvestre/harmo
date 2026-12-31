//! The stretches of the analysis document in a key that is heard within a home key, which goes on beneath it.
//!
//! They are read from the readings ranked first at each slice once settled, as they follow one another. Where the home key comes
//! back, the chords are offered from home too (`offers::offered::from_home`).

use super::beneath::{Heading, NamedReading, ranked_first};
use super::cadences::CadenceContext;
use super::offered::moments::{OfferedMoment, offered_moments};
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::main_line::MainLine;
use crate::readers::Finding;
use crate::readers::key_beneath::{ShownBy, Visit, visits};
use crate::score::model::Score;
use crate::score::slicing::Slice;
use crate::theory::label::Label;
use serde::Serialize;

/// A stretch in one key, heard within a home key.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct KeyBeneathOutput {
    /// The first slice of the stretch, and one past its last.
    pub slices: (usize, usize),
    /// When the stretch begins and ends, in quarter notes.
    pub start: f64,
    pub end: f64,
    pub measure: String,
    /// The key visited, and the home key that goes on beneath it.
    pub key: String,
    pub home: String,
    /// The numeral of the visited key's tonic triad in the home key, such as "iii".
    pub degree: String,
    pub shown_by: ShownBy,
    /// The chords of the stretch, each named from both keys.
    pub chords: Vec<ChordFromHome>,
    /// The relation in a sentence.
    pub says: String,
    /// The slice whose states show it: the last that begins within the settled lag of the chord that shows it.
    pub beam_slice: usize,
    /// The last slice that must have been heard before this can be said, and when that slice ends.
    pub given_slice: usize,
    pub given_at: f64,
    pub trace: Vec<Finding>,
}

/// A chord of a stretch, named in the key visited and from home.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ChordFromHome {
    pub slices: (usize, usize),
    pub reading: NamedReading,
    /// Its numeral in the home key, such as "V7/iii".
    pub from_home: String,
}

impl KeyBeneathOutput {
    /// Returns the chord of the stretch that covers a slice.
    pub fn chord_at(&self, slice: usize) -> Option<&ChordFromHome> {
        self.chords.iter().find(|chord| (chord.slices.0..chord.slices.1).contains(&slice))
    }

    pub fn covers(&self, slice: usize) -> bool {
        self.chord_at(slice).is_some()
    }
}

/// Lists the stretches of a score heard within a home key, where the rest of the document isn't wanted.
pub fn keys_beneath_of(
    score: &Score,
    (analysis, slices): (&Analysis, &[Slice]),
    config: &OfferConfig,
) -> Vec<KeyBeneathOutput> {
    let line = MainLine::of(analysis, slices, config);
    let context = CadenceContext { score, slices, analysis, config, line: &line };
    keys_beneath_output(&context, &offered_moments(&context))
}

/// Lists the stretches heard within a home key, in time order.
pub fn keys_beneath_output(context: &CadenceContext, offered: &[OfferedMoment]) -> Vec<KeyBeneathOutput> {
    let line = ranked_first(context.slices, offered);
    let chords: Vec<Label> = line.iter().map(|heading| heading.chord.label).collect();
    visits(&chords).iter().map(|visit| describe(context, &line, visit)).collect()
}

fn describe(context: &CadenceContext, line: &[Heading], visit: &Visit) -> KeyBeneathOutput {
    let stretch = &line[visit.first..=visit.last];
    let (first, last) = (&stretch[0], &stretch[stretch.len() - 1]);
    let lag = context.config.settled_lag;
    let shown_at = visit.known_by.map_or(context.slices.len() - 1, |chord| line[chord].slices.0);
    let known = Heard::at(context.analysis, context.slices, shown_at, lag);
    let measure = context.slices[first.slices.0].measure;
    KeyBeneathOutput {
        slices: (first.slices.0, last.slices.1),
        start: first.chord.start,
        end: last.chord.end,
        measure: context.score.measures[measure].number.clone(),
        key: visit.key.name(),
        home: visit.home.name(),
        degree: visit.degree(),
        shown_by: visit.shown_by,
        chords: stretch.iter().map(|heading| from_home(visit, heading)).collect(),
        says: sentence(visit),
        beam_slice: known.last(),
        given_slice: known.given_through(),
        given_at: known.given_at(),
        trace: visit.found.clone(),
    }
}

fn from_home(visit: &Visit, heading: &Heading) -> ChordFromHome {
    let label = &heading.chord.label;
    ChordFromHome {
        slices: heading.slices,
        reading: NamedReading::of(label),
        from_home: visit.from_home(label),
    }
}

fn sentence(visit: &Visit) -> String {
    let (key, home, degree) = (visit.key.in_words(), visit.home.in_words(), visit.degree());
    let relation = match visit.shown_by {
        ShownBy::MainKey => format!("The main key is {home}, in which the music opened"),
        _ => format!("It is within {home}, which goes on beneath it"),
    };
    format!("The music is in {key} here. {relation}: {key} is the key of its {degree}.")
}
