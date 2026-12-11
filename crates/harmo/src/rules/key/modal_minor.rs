//! Decides, for each minor key,
//! whether a slice is heard against the natural minor profile rather than the harmonic minor one.
//!
//! A minor key is established by its raised leading tone,
//! or by a piece that opens on its tonic triad. Once the key is established,
//! a later stretch without the raised leading tone is heard
//! as the natural form of the same minor key, whose seventh degree is the subtonic,
//! rather than as its relative major.

use crate::memory::pitch::PitchMemory;
use crate::pitch::pitch_class;
use crate::score::slicing::Slice;

/// The raised leading tone, in semitones above the tonic.
const LEADING_TONE: usize = 11;

/// Reports whether the minor key on the tonic pitch class `tonic` is scored with the natural minor
/// profile at a slice: it was established earlier, by its raised leading tone or by the piece's opening
/// chord, and its raised leading tone has not sounded in the last `look_back` quarter notes
/// or in the slice itself.
pub fn is_modal_minor(memory: &PitchMemory, slice: &Slice, tonic: usize, look_back: f64) -> bool {
    let leading_tone = (tonic + LEADING_TONE) % 12;
    let is_established = memory.heard_before[leading_tone] || memory.opening_minor_tonic == Some(tonic);
    let sounds = |pc: usize| slice.notes.iter().any(|note| pitch_class(note.tpc) as usize == pc);
    let is_recent = memory.last_ended[leading_tone] > slice.start - look_back || sounds(leading_tone);
    is_established && !is_recent
}
