//! The chords in groups: a chord and the other forms of it that follow at once, with another bass or seventh.

use super::ChordHeard;
use super::voice_leading::is_same_chord;

/// The quarter notes for which a chord counts at most, two bars of common time, so that the chord held for a page weighs no
/// more than one held for a phrase member.
const LONGEST: f64 = 8.0;
const NEAR: f64 = 1e-3;

/// Chords in a row that are forms of one chord, by the places of the first and the last.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub first: usize,
    pub last: usize,
    /// The strongest beat on which one of its forms begins.
    pub level: u8,
    pub length: f64,
}

impl Group {
    /// The chords from the first to the last taken together, whichever they are.
    pub fn of(chords: &[ChordHeard], first: usize, last: usize) -> Group {
        let members = &chords[first..=last];
        let length: f64 = members.iter().map(|chord| chord.end - chord.start).sum();
        let level = members.iter().map(|chord| chord.level).max().unwrap_or(0);
        Group { first, last, level, length: length.min(LONGEST) }
    }

    /// Whether it lasts longer than another by more than what adding up durations can put wrong.
    pub fn is_longer_than(&self, other: &Group) -> bool {
        self.length > other.length + NEAR
    }

    pub fn members(self) -> std::ops::RangeInclusive<usize> {
        self.first..=self.last
    }
}

/// Returns the groups that the chords make, in order.
pub fn groups_of(chords: &[ChordHeard]) -> Vec<Group> {
    let goes_on = |before: &ChordHeard, after: &ChordHeard| {
        is_same_chord(&before.label, &after.label) && follows(before, after)
    };
    let mut first = 0;
    let mut group = |forms: &[ChordHeard]| {
        let group = Group::of(chords, first, first + forms.len() - 1);
        first += forms.len();
        group
    };
    chords.chunk_by(goes_on).map(&mut group).collect()
}

/// Whether a chord begins as the one before it ends, with no silence between.
pub fn follows(before: &ChordHeard, after: &ChordHeard) -> bool {
    after.start - before.end < NEAR
}
