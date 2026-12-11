//! An analysis's key areas.
//!
//! A key area is a maximal stretch of frames whose labels share one local key.
//! An applied chord, such as V/V, tonicizes a key without leaving the local key,
//! so it does not end an area.

use crate::theory::key::Key;
use crate::theory::label::Label;

/// One key area: its first frame, one past its last, and its key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyArea {
    pub start: usize,
    pub end: usize,
    pub key: Key,
}

/// Splits labeled frames into key areas.
/// An area begins at its first labeled frame; unlabeled frames belong to the area before them.
pub fn key_areas(frames: &[Option<Label>]) -> Vec<KeyArea> {
    let mut areas: Vec<KeyArea> = Vec::new();
    for (frame, label) in frames.iter().enumerate() {
        let Some(label) = label else {
            continue;
        };
        if areas.last().is_none_or(|a| a.key != label.key) {
            if let Some(last) = areas.last_mut() {
                last.end = frame;
            }
            areas.push(KeyArea { start: frame, end: frames.len(), key: label.key });
        }
    }
    areas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::chord::{Chord, Quality};

    fn frames(keys: &str) -> Vec<Option<Label>> {
        let label = |c: char| {
            let key = Key::parse(&c.to_string(), "major")?;
            Some(Label::new(key, None, Chord::new(key.tonic, Quality::Major), key.tonic))
        };
        keys.chars().map(|c| if c == '-' { None } else { label(c) }).collect()
    }

    #[test]
    fn areas_split_where_the_key_changes() {
        let starts: Vec<usize> = key_areas(&frames("CCGGGC")).iter().map(|a| a.start).collect();
        assert_eq!(starts, vec![0, 2, 5]);
    }

    #[test]
    fn unlabeled_frames_belong_to_the_area_before() {
        assert_eq!(key_areas(&frames("CC--G"))[0].end, 4);
    }
}
