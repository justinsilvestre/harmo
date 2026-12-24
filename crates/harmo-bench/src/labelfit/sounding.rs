//! How long each pitch class sounds over any span of a score, summed over voices.

use harmo::pitch::pitch_class;
use harmo::score::model::Offset;
use harmo::score::slicing::Slice;

/// A set of pitch classes, one bit per class (C = bit 0).
pub type PitchClassSet = u16;

/// Cumulative sounding time of each pitch class, in quarter notes, so that any span can be read in constant time.
pub struct Sounding {
    starts: Vec<Offset>,
    /// The sounding time of each pitch class before each slice.
    before: Vec<[f64; 12]>,
    /// How many voices sound each pitch class during each slice.
    voices: Vec<[f64; 12]>,
}

/// The sounding time of a span's chord tones and of all its notes, in quarter notes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fit {
    pub chord_tones: f64,
    pub total: f64,
}

impl Fit {
    /// Returns the share of the sounding time that belongs to chord tones, or `None` when nothing sounds.
    pub fn share(self) -> Option<f64> {
        (self.total > 1e-9).then_some(self.chord_tones / self.total)
    }
}

impl std::ops::Add for Fit {
    type Output = Fit;

    fn add(self, other: Fit) -> Fit {
        Fit { chord_tones: self.chord_tones + other.chord_tones, total: self.total + other.total }
    }
}

impl Sounding {
    pub fn new(slices: &[Slice]) -> Sounding {
        let mut before = Vec::with_capacity(slices.len());
        let mut voices = Vec::with_capacity(slices.len());
        let mut running = [0.0; 12];
        for slice in slices {
            let mut counts = [0.0; 12];
            for note in &slice.notes {
                counts[pitch_class(note.tpc) as usize] += 1.0;
            }
            before.push(running);
            for (total, count) in running.iter_mut().zip(counts) {
                *total += count * slice.duration;
            }
            voices.push(counts);
        }
        Sounding { starts: slices.iter().map(|s| s.start).collect(), before, voices }
    }

    /// Returns how much of the span from `start` to `end` the chord's pitch classes fill.
    pub fn fit(&self, start: Offset, end: Offset, chord: PitchClassSet) -> Fit {
        let mut fit = Fit::default();
        for (pc, time) in self.durations(start, end).into_iter().enumerate() {
            fit.total += time;
            if chord & (1 << pc) != 0 {
                fit.chord_tones += time;
            }
        }
        fit
    }

    /// Returns how long each pitch class sounds from `start` to `end`, summed over voices.
    pub fn durations(&self, start: Offset, end: Offset) -> [f64; 12] {
        let (from, to) = (self.cumulative(start), self.cumulative(end));
        std::array::from_fn(|pc| (to[pc] - from[pc]).max(0.0))
    }

    fn cumulative(&self, time: Offset) -> [f64; 12] {
        let index = self.starts.partition_point(|&s| s <= time).saturating_sub(1);
        let Some(before) = self.before.get(index) else {
            return [0.0; 12];
        };
        let elapsed = (time - self.starts[index]).max(0.0);
        let mut result = *before;
        for (total, count) in result.iter_mut().zip(self.voices[index]) {
            *total += count * elapsed;
        }
        result
    }
}

/// Returns the set of pitch classes of spelled pitches.
pub fn pitch_class_set(tpcs: impl IntoIterator<Item = harmo::pitch::Tpc>) -> PitchClassSet {
    tpcs.into_iter().fold(0, |set, tpc| set | 1 << pitch_class(tpc))
}
