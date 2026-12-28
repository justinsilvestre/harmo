//! The bass remembered: the low note a listener keeps hearing as the bass after the lowest
//! sounding notes have moved up into another voice or fallen silent.
//! It depends only on the notes, so it is kept once per slice and shared by every interpretation.

use super::kind::MemoryKind;
use crate::engine::rule::{Citation, Param};
use crate::pitch::Tpc;
use crate::rules::sources::{KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};
use crate::score::slicing::Slice;

pub const BASS_HELD: MemoryKind = MemoryKind {
    id: "memory.bass",
    summary: "The bass the listener holds: the lowest note heard, kept as the bass while the lowest \
              notes sounding lie more than a leap above it, as an accompaniment that moves up into \
              an inner voice or a melody left alone does, and while no note has sounded lower, for a \
              few quarter notes after it was last heard. A lowest note within the leap continues the \
              bass line and becomes the bass held.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 115 (the left hand's other notes are inner voices filling in the chord, not part of \
                      the bass line, and create no inversion)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 134 (the real bass note depends on metric placement, duration and register)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 99–100, 102–104 (a large leap separates two streams; a stream is heard on through a \
                      short silence, but not through a long one)",
        },
    ],
    params: &[LEAP, SPAN],
};

/// The interval above the bass held beyond which a lowest note belongs to another voice.
pub const LEAP: Param = Param {
    index: 0,
    name: "leap",
    default: 12.0,
    unit: "semitones",
    provenance: "chosen: round 51 (an octave; Kostka, Payne and Almén \
                 2023, p. 134: the real bass depends on register); measured: round 51, with the remembered root \
                 offered (19 / 24: tune experts' shared reading +0.02 / +0.02 against +0.05 at 12, fewer offered)",
};

/// How long the bass is held after it was last heard.
pub const SPAN: Param = Param {
    index: 1,
    name: "span",
    default: 2.0,
    unit: "quarter notes",
    provenance: "chosen: round 51 (about a second at a moderate tempo, after which Temperley's stream \
                 model begins a new stream rather than continue one through silence, 2001, pp. 102, 104); measured: \
                 round 51, with the remembered root offered (1 / 4: tune experts' shared reading +0.03 / +0.08 \
                 against +0.05 at 2; at 4 unexplained alternatives rise beyond what they earn in Mozart and \
                 Beethoven variations)",
};

/// A note heard as the bass, with when it last sounded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeardBass {
    pub midi: i32,
    pub tpc: Tpc,
    /// When the note last stopped sounding, in quarter notes from the start of the piece.
    pub ended: f64,
    /// The last slice where it sounded.
    pub slice: u32,
    /// The metric level at the note's onset.
    pub onset_level: u8,
}

/// What the listener holds as the bass at one slice.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BassMemory {
    /// The bass line's latest note, sounding or remembered.
    pub held: Option<HeardBass>,
    /// The bass held, where it lies below every note sounding in the slice: the bass remembered
    /// but not heard there.
    pub remembered: Option<HeardBass>,
}

impl BassMemory {
    /// Returns the memory at slice `index`, given the memory at the slice before it, if any,
    /// and the values of `BASS_HELD`'s parameters.
    pub fn after(before: Option<&BassMemory>, slices: &[Slice], index: usize, params: &[f64]) -> BassMemory {
        let slice = &slices[index];
        let (leap, span) = (LEAP.read(params) as i32, SPAN.read(params));
        let still_held = |held: &HeardBass| slice.start - held.ended <= span;
        let held = before.and_then(|b| b.held).filter(still_held);
        let Some(low) = slice.bass() else {
            return BassMemory { held, remembered: held };
        };
        let ended = slice.start + slice.duration;
        let (midi, tpc, onset_level) = (low.midi, low.tpc, low.onset_level);
        let sounding = HeardBass { midi, tpc, ended, slice: index as u32, onset_level };
        match held {
            Some(held) if low.midi - held.midi > leap => {
                BassMemory { held: Some(held), remembered: Some(held) }
            }
            _ => BassMemory { held: Some(sounding), remembered: None },
        }
    }

    /// Returns the memory at every slice of a score, in order.
    pub fn of_every_slice(slices: &[Slice], params: &[f64]) -> Vec<BassMemory> {
        let mut memories: Vec<BassMemory> = Vec::with_capacity(slices.len());
        for index in 0..slices.len() {
            memories.push(BassMemory::after(memories.last(), slices, index, params));
        }
        memories
    }
}
