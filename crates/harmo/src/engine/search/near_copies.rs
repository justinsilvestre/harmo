//! Near-copies: hypotheses whose readings of the recent music say the same thing.
//!
//! Two hypotheses are near-copies when, over the recent music, they read the same chords
//! with the same basses in the same keys and functions, and differ at most in where a change falls
//! within one stretch of sounding notes: a run of slices over which the set of sounding pitch classes
//! stays the same. Different chords over the same span are never near-copies.

use crate::engine::layers::Layers;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::score::slicing::Slice;
use std::hash::{Hash, Hasher};

/// Where near-copies are found and collapsed to one place in the beam.
pub const NEAR_COPIES_CODE: &str = concat!(file!(), ":", line!());

/// Returns, for each slice, the index of the first slice of its stretch of sounding notes:
/// the longest run of slices ending with it in which every slice sounds the same set of pitch classes.
pub fn stretch_starts(slices: &[Slice]) -> Vec<u32> {
    let classes =
        |slice: &Slice| slice.notes.iter().fold(0u16, |set, note| set | 1 << note.midi.rem_euclid(12));
    let mut starts = Vec::with_capacity(slices.len());
    for (index, slice) in slices.iter().enumerate() {
        let same = index > 0 && classes(&slices[index - 1]) == classes(slice);
        starts.push(if same { starts[index - 1] } else { index as u32 });
    }
    starts
}

/// What a fingerprint of a reading needs: the stored hypotheses, the slices, their stretches,
/// and how far back, in quarter notes from the slice `at`, readings are compared.
pub struct Recent<'a> {
    pub layers: &'a Layers,
    pub slices: &'a [Slice],
    pub stretches: &'a [u32],
    pub at: usize,
    pub window: f64,
}

impl Recent<'_> {
    /// Returns a fingerprint of the reading that ends in `last`, after the stored hypotheses up to `previous`
    /// (the last hypothesis of the segment before it, or `KeyHypothesisId::NONE`): each segment that
    /// sounds in the window, with its chord, bass, key and function, and the stretch in which it begins.
    pub fn print(&self, last: KeySegment, previous: KeyHypothesisId) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let since = self.slices[self.at].start - self.window;
        let (mut segment, mut previous) = (last, previous);
        loop {
            segment.heard.chord.hash(&mut hasher);
            segment.heard.bass_tpc().hash(&mut hasher);
            segment.function.hash(&mut hasher);
            let start = segment.heard.start as usize;
            if self.slices[start].start <= since {
                break;
            }
            self.stretches[start].hash(&mut hasher);
            if previous == KeyHypothesisId::NONE {
                break;
            }
            segment = self.layers.segment(previous);
            previous = self.layers.key.get(previous).previous;
        }
        hasher.finish()
    }

    /// Returns a fingerprint of where the segments of a stored hypothesis begin within the window, and of the
    /// slice at which the window is left.
    /// With `kin` 1, also of each segment's root; 2, its root and bass; 3, its triad and bass; 4, its chord and
    /// bass.
    pub fn spans_of(&self, hypothesis: KeyHypothesisId, kin: u8) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let since = self.slices[self.at].start - self.window;
        let mut last = hypothesis;
        while last != KeyHypothesisId::NONE {
            let heard = self.layers.segment(last).heard;
            let start = heard.start as usize;
            if kin >= 1 {
                heard.chord.root.hash(&mut hasher);
            }
            if kin >= 2 {
                heard.bass_tpc().hash(&mut hasher);
            }
            if kin == 3 {
                heard.chord.quality.triad().hash(&mut hasher);
            }
            if kin >= 4 {
                heard.chord.quality.hash(&mut hasher);
            }
            if self.slices[start].start <= since {
                break;
            }
            start.hash(&mut hasher);
            last = self.layers.key.get(last).previous;
        }
        hasher.finish()
    }

    /// Returns the fingerprint of a stored hypothesis's reading.
    pub fn print_of(&self, hypothesis: KeyHypothesisId) -> u64 {
        if hypothesis == KeyHypothesisId::NONE {
            return 0;
        }
        self.print(self.layers.segment(hypothesis), self.layers.key.get(hypothesis).previous)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;

    /// One slice per quarter note, each sounding the given MIDI notes.
    fn slices(chords: &[&[i32]]) -> Vec<Slice> {
        let note = |&midi: &i32| SliceNote {
            tpc: tpc_from_name("C").unwrap(),
            midi,
            attacked: true,
            onset_level: 2,
            part: 0,
            voice: 1,
            melody: false,
        };
        let slice = |(index, notes): (usize, &&[i32])| Slice {
            start: index as f64,
            duration: 1.0,
            notes: notes.iter().map(note).collect(),
            measure: 0,
            metric_level: 2,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        };
        chords.iter().enumerate().map(slice).collect()
    }

    #[test]
    fn a_stretch_lasts_while_the_same_pitch_classes_sound() {
        // C E G, then the same pitch classes in another voicing, then C E A, then a rest.
        let slices = slices(&[&[60, 64, 67], &[48, 64, 79], &[60, 64, 69], &[]]);
        assert_eq!(stretch_starts(&slices), vec![0, 0, 2, 3]);
    }
}
