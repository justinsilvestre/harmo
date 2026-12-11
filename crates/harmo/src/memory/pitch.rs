//! The pitch memory: how much each pitch class has sounded, recent music counting most.
//! It depends only on the notes, so it is kept once per slice and shared by every interpretation.

use super::kind::MemoryKind;
use crate::engine::rule::{Citation, Param};
use crate::pitch::pitch_class;
use crate::rules::sources::{SCHULTZ_ET_AL_2018, TEMPERLEY_2001};
use crate::score::slicing::Slice;

pub const PITCH: MemoryKind = MemoryKind {
    id: "memory.pitch",
    summary: "How long each pitch class has sounded in the slice and in the music of its phrase \
              before it, each note counting by its duration and earlier music counting for less \
              the further back it is, half as much every sixteen quarter notes, up to 64 quarter \
              notes back. A fermata ends a phrase in a chorale, so the fading sum starts afresh \
              after it. Also which pitch classes have sounded at all before the slice, when each \
              last sounded, and the minor tonic, if any, of the opening chord.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 187–188 (a segment heard in context; key has inertia; KPR 1)",
        },
        Citation {
            source: SCHULTZ_ET_AL_2018,
            locator: "p. 69 (a phrase of a Bach chorale ends where the voices reach a fermata)",
        },
    ],
    params: &[HALF_LIFE, REACH],
};

/// The distance back at which a slice's weight halves.
pub const HALF_LIFE: Param = Param {
    index: 0,
    name: "half_life",
    default: 16.0,
    unit: "quarter notes",
    provenance: "measured: 14ea08d, round 4 (6 / 10 / 16 at weight 1: tune full -0.59 / -0.32 / -0.26; 12 / 16 / 20 at weight 0.5: -0.14 / -0.03 / -0.04); measured: sweeps/round7-constants.json, round 7 (8 / 12 / 24 / 32: tune full -0.33 / -0.08 / -0.07 / -0.16; kept)",
};

/// How far back the fading sum reaches.
pub const REACH: Param = Param {
    index: 1,
    name: "reach",
    default: 64.0,
    unit: "quarter notes",
    provenance: "chosen: 14ea08d, round 4 (four half-lives, where weights have fallen to a sixteenth); measured: sweeps/round7-constants.json, round 7 (32 / 48 / 96 / 128: tune full -0.20 / -0.06 / -0.02 / -0.02; kept)",
};

/// The minor third, in semitones above the tonic.
const MINOR_THIRD: usize = 3;

/// What the listener remembers of the pitch classes heard up to and including one slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchMemory {
    /// The fading sum of each pitch class's sounding duration, in the slice and in its phrase before it.
    pub weights: [f32; 12],
    /// Whether each pitch class sounded anywhere before the slice.
    pub heard_before: [bool; 12],
    /// When each pitch class last stopped sounding before the slice, in quarter notes from the start
    /// of the piece: the end of the latest earlier slice that holds it, or minus infinity.
    pub last_ended: [f64; 12],
    /// The pitch class of the bass of the piece's first slice, when its minor third sounds above it.
    pub opening_minor_tonic: Option<usize>,
}

impl PitchMemory {
    /// Returns the memory at slice `index`, given the memory at the slice before it, if any,
    /// and the values of `PITCH`'s parameters.
    pub fn after(
        before: Option<&PitchMemory>,
        slices: &[Slice],
        index: usize,
        params: &[f64],
    ) -> PitchMemory {
        let window = Window { half_life: HALF_LIFE.read(params), reach: REACH.read(params) };
        let (mut heard_before, mut last_ended) = ([false; 12], [f64::NEG_INFINITY; 12]);
        if let (Some(before), Some(previous)) = (before, index.checked_sub(1).map(|i| &slices[i])) {
            (heard_before, last_ended) = (before.heard_before, before.last_ended);
            for note in &previous.notes {
                let pc = pitch_class(note.tpc) as usize;
                heard_before[pc] = true;
                last_ended[pc] = last_ended[pc].max(previous.start + previous.duration);
            }
        }
        PitchMemory {
            weights: window_weights(slices, index, window),
            heard_before,
            last_ended,
            opening_minor_tonic: slices.first().and_then(opening_minor_tonic),
        }
    }

    /// Returns the memory at every slice of a score, in order.
    pub fn of_every_slice(slices: &[Slice], params: &[f64]) -> Vec<PitchMemory> {
        let mut memories: Vec<PitchMemory> = Vec::with_capacity(slices.len());
        for index in 0..slices.len() {
            memories.push(PitchMemory::after(memories.last(), slices, index, params));
        }
        memories
    }
}

/// The extent of the fading sum before a slice, in quarter notes.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Window {
    half_life: f64,
    reach: f64,
}

/// Sums the sounding duration of each pitch class in the slice
/// and in the music of its phrase heard before it, tapering with distance.
fn window_weights(slices: &[Slice], index: usize, window: Window) -> [f32; 12] {
    let slice = &slices[index];
    let in_phrase = |other: &&Slice| other.phrase == slice.phrase;
    let before = slices[..index]
        .iter()
        .rev()
        .take_while(in_phrase)
        .take_while(|s| s.start + s.duration > slice.start - window.reach);
    let mut weights = [0.0; 12];
    let mut add = |other: &Slice, weight: f64| {
        for note in &other.notes {
            weights[pitch_class(note.tpc) as usize] += weight as f32;
        }
    };
    add(slice, slice.duration);
    for other in before {
        let distance = slice.start - (other.start + other.duration / 2.0);
        add(other, 0.5f64.powf(distance / window.half_life) * other.duration);
    }
    weights
}

/// Returns the pitch class of the bass of an opening slice when its minor third sounds above it.
fn opening_minor_tonic(slice: &Slice) -> Option<usize> {
    let bass = pitch_class(slice.notes.iter().min_by_key(|note| note.midi)?.tpc) as usize;
    let third = (bass + MINOR_THIRD) % 12;
    slice.notes.iter().any(|note| pitch_class(note.tpc) as usize == third).then_some(bass)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;

    fn slice(start: f64, names: &[&str]) -> Slice {
        let note = |(i, name): (usize, &&str)| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 48 + 4 * i as i32,
            attacked: true,
            onset_level: 0,
            part: 0,
            voice: 1,
            melody: false,
        };
        Slice {
            start,
            duration: 4.0,
            notes: names.iter().enumerate().map(note).collect(),
            measure: start as usize / 4,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    fn default_window() -> Window {
        Window { half_life: 16.0, reach: 64.0 }
    }

    fn weight(weights: &[f32; 12], name: &str) -> f32 {
        weights[pitch_class(tpc_from_name(name).unwrap()) as usize]
    }

    fn pc(name: &str) -> usize {
        pitch_class(tpc_from_name(name).unwrap()) as usize
    }

    fn memories(slices: &[Slice]) -> Vec<PitchMemory> {
        PitchMemory::of_every_slice(slices, &[HALF_LIFE.default, REACH.default])
    }

    #[test]
    fn window_weights_stop_at_the_start_of_the_phrase() {
        let mut slices = [slice(0.0, &["C"]), slice(4.0, &["D"])];
        slices[1].phrase = 1;
        assert_eq!(weight(&window_weights(&slices, 1, default_window()), "C"), 0.0);
    }

    #[test]
    fn window_weights_fade_with_distance() {
        let slices = [slice(0.0, &["C"]), slice(12.0, &["D"]), slice(16.0, &["E"])];
        let weights = window_weights(&slices, 2, default_window());
        assert!(weight(&weights, "D") > weight(&weights, "C"));
    }

    #[test]
    fn window_weights_ignore_the_music_after_the_slice() {
        let slices = [slice(0.0, &["C"]), slice(4.0, &["D"])];
        assert_eq!(weight(&window_weights(&slices, 0, default_window()), "D"), 0.0);
    }

    #[test]
    fn a_pitch_class_is_heard_before_the_slices_after_it() {
        let slices = [slice(0.0, &["C"]), slice(4.0, &["D"]), slice(8.0, &["E"])];
        assert!(memories(&slices)[2].heard_before[pc("C")]);
    }

    #[test]
    fn a_slice_s_own_pitch_classes_are_not_heard_before_it() {
        let slices = [slice(0.0, &["C"]), slice(4.0, &["D"])];
        assert!(!memories(&slices)[1].heard_before[pc("D")]);
    }

    #[test]
    fn a_pitch_class_last_ended_with_the_latest_slice_that_held_it() {
        let slices = [slice(0.0, &["C"]), slice(4.0, &["C"]), slice(8.0, &["E"])];
        assert_eq!(memories(&slices)[2].last_ended[pc("C")], 8.0);
    }

    #[test]
    fn an_opening_minor_triad_names_its_tonic() {
        let slices = [slice(0.0, &["A", "C", "E"])];
        assert_eq!(memories(&slices)[0].opening_minor_tonic, Some(pc("A")));
    }
}
