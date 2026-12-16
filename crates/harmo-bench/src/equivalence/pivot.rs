//! The pivot-placement equivalence: two readings make the same change of key at different chords,
//! and between the two changes name chords common to both keys, each in its own key.
//!
//! A modulation usually passes through one or more chords common to both keys, which the analyst writes
//! in both (Kostka, Payne and Almén 2023, pp. 302–304; Burstein and Straus 2016, pp. 371–372), and where
//! the new key begins is "open to differing interpretations" (Kostka, Payne and Almén 2023, p. 304).
//! A label names one key per frame, so two analysts may write the change at different common chords.

use harmo::readers::tonicization::key_areas::{KeyArea, key_areas};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo::theory::pivot::can_pivot;

/// The key area that a frame lies in, with the keys of the areas just before and after it (`KeyChanges::around`).
pub type Around = Option<(KeyArea, Option<Key>, Option<Key>)>;

/// A reading's key areas, with the area that each frame lies in.
pub struct KeyChanges {
    areas: Vec<KeyArea>,
    /// For each frame from `offset` on, the index of its area, or `None` before the first label.
    of: Vec<Option<usize>>,
    /// The first frame that `of` covers; frames before it lie in no area.
    offset: usize,
    /// The number of frames in the piece: frames after those that `of` covers lie in the last area.
    count: usize,
}

impl KeyChanges {
    pub fn new(labels: &[Option<Label>]) -> KeyChanges {
        KeyChanges::within(labels, (0, labels.len()))
    }

    /// Returns the key areas of a reading that gives `part` from frame `offset` on and no label elsewhere, in a
    /// piece of `count` frames. As in `key_areas`, the frames after the last label belong to the last area.
    pub fn within(part: &[Option<Label>], (offset, count): (usize, usize)) -> KeyChanges {
        let mut areas = key_areas(part);
        let mut of = vec![None; part.len()];
        for (index, area) in areas.iter_mut().enumerate() {
            of[area.start..area.end].fill(Some(index));
            area.start += offset;
            area.end += offset;
        }
        if let Some(last) = areas.last_mut() {
            last.end = count;
        }
        KeyChanges { areas, of, offset, count }
    }

    /// Returns the key area that the frame lies in, with the keys of the areas just before and after it.
    pub fn around(&self, frame: usize) -> Around {
        let index = self.area_of(frame)?;
        let key_of =
            |index: Option<usize>| index.and_then(|index| self.areas.get(index)).map(|area| area.key);
        Some((self.areas[index], key_of(index.checked_sub(1)), key_of(Some(index + 1))))
    }

    /// Returns the index of the area that the frame lies in, if any.
    fn area_of(&self, frame: usize) -> Option<usize> {
        let index = frame.checked_sub(self.offset)?;
        match self.of.get(index) {
            Some(area) => *area,
            None => (frame < self.count).then(|| self.areas.len().checked_sub(1)).flatten(),
        }
    }
}

/// The frames between two readings' places for one change of key,
/// where the reading that changes early is already in the new key and the other still in the old one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PivotGap {
    pub from: Key,
    pub to: Key,
    pub start: usize,
    pub end: usize,
}

impl PivotGap {
    pub fn frames(self) -> usize {
        self.end - self.start
    }

    /// Reports whether every chord that each reading names in the gap can serve as a pivot between the two keys.
    pub fn is_common_run<const N: usize>(self, readings: [&[Option<Label>]; N]) -> bool {
        let is_common = |label: &Label| can_pivot(label.chord(), self.from, self.to);
        readings.iter().all(|labels| labels[self.start..self.end].iter().flatten().all(is_common))
    }
}

/// Returns the gap that the frame lies in when the two readings make the same change of key,
/// from the same key to the same key, one of them before the frame and the other after it,
/// each holding its key across the other's change.
pub fn shared_change(a: &KeyChanges, b: &KeyChanges, frame: usize) -> Option<PivotGap> {
    shared_change_around(a.around(frame), b.around(frame))
}

/// As `shared_change`, from the key areas that the frame lies in, in the two readings, and those around them.
pub fn shared_change_around(a: Around, b: Around) -> Option<PivotGap> {
    early_and_late(a, b).or_else(|| early_and_late(b, a))
}

fn early_and_late(early: Around, late: Around) -> Option<PivotGap> {
    let ((new, entered_from, _), (old, _, left_for)) = (early?, late?);
    let (entered_from, left_for) = (entered_from?, left_for?);
    let is_same_change = entered_from == old.key && left_for == new.key;
    let holds_across = old.start < new.start && new.end > old.end;
    (is_same_change && holds_across).then_some(PivotGap {
        from: old.key,
        to: new.key,
        start: new.start,
        end: old.end,
    })
}
