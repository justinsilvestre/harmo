//! What the chords of a history cost beside the notes, by which one history is told rather than another in the same keys. A
//! listener state stays in play as long as nothing rules it out, so a history that led to it may name chords that hardly any note
//! states. A chord label chooses the "alphabet" of notes "most appropriate for encoding the pitches of the segment"
//! (Temperley 2001, pp. 327–328): naming a chord costs one choice of root and quality, and each note outside it, one choice
//! of pitch class.

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeySegment;
use crate::offers::beat::BEAT_LEVEL;
use crate::offers::evidence::notes::set_of;
use crate::offers::order::cost::NOTE;
use crate::pitch::{Tpc, pitch_class};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, QUALITIES};
use crate::theory::pitch_class_fit::PcSet;

pub struct ChordTerms {
    slices: Vec<Heard>,
    sets: FastHashMap<Chord, PcSet>,
}

struct Heard {
    /// The pitch classes sounding.
    sounding: PcSet,
    /// Those of them not heard before in the beat.
    first_in_beat: PcSet,
    lowest: Option<u8>,
}

impl ChordTerms {
    pub fn of(slices: &[Slice]) -> ChordTerms {
        let mut in_beat: PcSet = 0;
        let heard = slices.iter().map(|slice| {
            if slice.metric_level >= BEAT_LEVEL {
                in_beat = 0;
            }
            let sounding = slice.notes.iter().fold(0, |set, note| set | 1 << pitch_class(note.tpc));
            let first_in_beat = sounding & !in_beat;
            in_beat |= sounding;
            Heard { sounding, first_in_beat, lowest: slice.bass().map(|note| pitch_class(note.tpc)) }
        });
        ChordTerms { slices: heard.collect(), sets: FastHashMap::default() }
    }

    /// The log probability that a history gains at slice `at` by hearing `segment`'s chord there: each note outside it counts
    /// once in a beat.
    pub fn going_on(&mut self, at: usize, segment: &KeySegment) -> f64 {
        self.outside(self.slices[at].first_in_beat, segment.heard.chord)
    }

    /// The log probability that a history gains at slice `at` by beginning `segment`'s chord there: the chord is named, and its
    /// bass too where that is not the lowest note.
    pub fn beginning(&mut self, at: usize, segment: &KeySegment) -> f64 {
        let named = -((12 * QUALITIES.len()) as f64).ln();
        let is_on_bass = |bass: Tpc| self.slices[at].lowest.is_none_or(|lowest| lowest == pitch_class(bass));
        let bass = if is_on_bass(segment.heard.bass_tpc()) { 0.0 } else { -NOTE.ln() };
        named + bass + self.outside(self.slices[at].sounding, segment.heard.chord)
    }

    fn outside(&mut self, notes: PcSet, chord: Chord) -> f64 {
        let members = *self.sets.entry(chord).or_insert_with(|| set_of(chord));
        -NOTE.ln() * f64::from((notes & !members).count_ones())
    }
}
