//! The chords that decorate another chord, which goes on beneath them.
//!
//! Some only decorate (`kinds`): a passing or neighboring chord between two statements of one chord, a tonic that passes
//! inside a dominant, a row of sixth chords, a six-four over the bass of its dominant. Others have work of their own from one
//! chord to the next, and decorate a chord that goes on over a longer span (`longer_span`).
//!
//! This reads the chords ranked first as they follow one another and adds nothing to any score. Each statement tells what had
//! to be heard before it could be made (`Decoration::known_by`), and uses nothing later.

mod groups;
mod kinds;
mod longer_span;
pub mod rules;
mod voice_leading;

use crate::readers::Finding;
use crate::theory::label::Label;
use groups::{Group, follows, groups_of};
use serde::Serialize;
use voice_leading::is_same_chord;

/// How many quarter notes the chords between two statements may last, two bars of common time: as long as the listener waits
/// before a reading counts as settled.
const LONGEST_BETWEEN: f64 = 8.0;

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
    /// It has work of its own from one chord to the next, and lies between two statements of the main chord over a longer span.
    BetweenStatements,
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
            How::BetweenStatements => "a chord between two statements of it",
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
    /// The chord whose beginning had to be heard before this could be said, or one past the last where the music had to end.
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
    let within = (0..groups.len()).flat_map(|main| longer_span::within_other_chord(&music, main));
    let tonics = (0..chords.len()).flat_map(|from| longer_span::within_tonic(&music, from));
    let mut found: Vec<Decoration> =
        between.chain(delayed).chain(moved).chain(within).chain(tonics).collect();
    found.sort_by_key(|decoration| (decoration.known_by, decoration.chord));
    let mut said: Vec<Decoration> = Vec::new();
    for later in found {
        let rules_out =
            |earlier: &Decoration| earlier.chord == later.chord || music.is_turned_round(earlier, &later);
        if !said.iter().any(rules_out) {
            said.push(later);
        }
    }
    said.sort_by_key(|decoration| decoration.chord);
    said
}

/// The chords, and the groups that the forms of one chord make.
struct Music<'a> {
    chords: &'a [ChordHeard],
    groups: &'a [Group],
}

impl Music<'_> {
    /// Whether a chord with work of its own would be said to decorate one that was said before to decorate it.
    fn is_turned_round(&self, earlier: &Decoration, later: &Decoration) -> bool {
        let main = self.group_of(later.main);
        later.how == How::BetweenStatements
            && main.members().contains(&earlier.chord)
            && is_same_chord(self.label(earlier.main), self.label(later.chord))
    }

    fn label(&self, chord: usize) -> &Label {
        &self.chords[chord].label
    }

    fn named(&self, chord: usize) -> String {
        named(self.label(chord))
    }

    fn is_ending(&self, group: &Group) -> bool {
        self.chords[group.first..=group.last].iter().any(|chord| chord.is_ending)
    }

    /// Whether a phrase or cadence ends on chords after a main chord. A chord that ends one is a goal, unless the main chord was
    /// the goal already.
    fn closes_between(&self, main: &Group, between: &Group) -> bool {
        self.is_ending(between) && !self.is_ending(main)
    }

    /// Returns the group to which a chord belongs.
    fn group_of(&self, chord: usize) -> &Group {
        &self.groups[self.groups.partition_point(|group| group.last < chord)]
    }

    fn is_unbroken(&self, from: usize, to: usize) -> bool {
        self.chords[from..=to].windows(2).all(|pair| follows(&pair[0], &pair[1]))
    }

    /// The quarter notes from the beginning of one chord to that of another.
    fn time_between(&self, from: usize, to: usize) -> f64 {
        self.chords[to].start - self.chords[from].start
    }

    fn decorate(
        &self,
        group: &Group,
        (main, known_by): (usize, usize),
        how: How,
        found: &[Finding],
    ) -> Vec<Decoration> {
        let one = |chord| Decoration { chord, main, how, resolves: false, known_by, found: found.to_vec() };
        group.members().map(one).collect()
    }
}

fn named(label: &Label) -> String {
    format!("{} in {}", label.figure(), label.key.name())
}
