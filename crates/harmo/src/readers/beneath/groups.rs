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
    pub fn members(self) -> std::ops::RangeInclusive<usize> {
        self.first..=self.last
    }
}

/// Returns the groups that the chords make, in order.
pub fn groups_of(chords: &[ChordHeard]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (at, chord) in chords.iter().enumerate() {
        let length = chord.end - chord.start;
        let goes_on = |group: &&mut Group| {
            is_same_chord(&chords[group.last].label, &chord.label) && follows(&chords[group.last], chord)
        };
        match groups.last_mut().filter(goes_on) {
            Some(group) => {
                group.last = at;
                group.level = group.level.max(chord.level);
                group.length = (group.length + length).min(LONGEST);
            }
            None => {
                groups.push(Group { first: at, last: at, level: chord.level, length: length.min(LONGEST) })
            }
        }
    }
    groups
}

/// Whether a chord begins as the one before it ends, with no silence between.
pub fn follows(before: &ChordHeard, after: &ChordHeard) -> bool {
    after.start - before.end < NEAR
}
