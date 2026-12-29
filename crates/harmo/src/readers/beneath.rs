//! The chords that only decorate another chord, which goes on beneath them: a passing or neighboring chord between two
//! statements of one chord, a tonic that passes inside a dominant, a row of sixth chords, a six-four over the bass of its
//! dominant.
//!
//! This reads the chords ranked first as they follow one another and adds nothing to any score. A chord between two others
//! is judged once the chord after it has begun, and from nothing later.

mod groups;
mod kinds;
pub mod rules;
mod voice_leading;

use crate::readers::Finding;
use crate::theory::label::Label;
use groups::{Group, groups_of};
use serde::Serialize;

/// A chord as it follows the one before it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChordHeard {
    pub label: Label,
    /// When it begins and ends, in quarter notes.
    pub start: f64,
    pub end: f64,
    /// The metrical level at which it begins, from 4 for a downbeat to 0 (`Slice::metric_level`).
    pub level: u8,
    /// Whether a cadence or a phrase is heard to end while it sounds.
    pub is_ending: bool,
}

/// How a chord decorates another.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// Its bass passes by step on the way from one note of the main chord to another.
    Passing,
    /// Its bass leaves a note of the main chord by step and goes back to it.
    Neighbor,
    /// Its bass is reached or left by step, and by a leap on the other side.
    IncompleteNeighbor,
    /// The bass of the main chord stays while the notes above it move.
    OverHeldBass,
    /// It delays the dominant over the dominant's own bass.
    CadentialSixFour,
}

impl How {
    /// Names it as a learner would read it: "a passing chord".
    pub fn in_words(self) -> &'static str {
        match self {
            How::Passing => "a passing chord",
            How::Neighbor => "a neighbor chord",
            How::IncompleteNeighbor => "an incomplete neighbor chord",
            How::OverHeldBass => "a chord over a held bass",
            How::CadentialSixFour => "a cadential six-four",
        }
    }
}

/// A chord that decorates another.
#[derive(Clone, Debug, PartialEq)]
pub struct Decoration {
    /// The chord that decorates, by its place among the chords.
    pub chord: usize,
    /// The chord that goes on beneath it, by the place of its statement that decided.
    pub main: usize,
    pub how: How,
    /// Whether it is a dominant that can as well be heard to go to the main chord by work of its own.
    pub resolves: bool,
    /// The chord whose beginning had to be heard before this could be said.
    pub known_by: usize,
    pub found: Vec<Finding>,
}

/// Returns the chords that decorate another, in time order, each once. Where a chord decorates in two ways, the one known
/// first is kept, since a listener has said it by the time the other shows.
pub fn decorations(chords: &[ChordHeard]) -> Vec<Decoration> {
    let groups = groups_of(chords);
    let music = Music { chords, groups: &groups };
    let delayed = (0..chords.len()).flat_map(|chord| kinds::delayed_dominant(&music, chord));
    let between = (0..groups.len()).flat_map(|main| kinds::between_statements(&music, main));
    let moved = (0..groups.len()).flat_map(|group| kinds::fifth_to_sixth(&music, group));
    let mut found: Vec<Decoration> = between.chain(delayed).chain(moved).collect();
    found.sort_by_key(|decoration| (decoration.chord, decoration.known_by));
    found.dedup_by_key(|decoration| decoration.chord);
    found
}

/// The chords, and the groups that the forms of one chord make.
struct Music<'a> {
    chords: &'a [ChordHeard],
    groups: &'a [Group],
}
