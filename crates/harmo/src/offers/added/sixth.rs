//! Round 66: adds to the chords offered at a moment the triad over the leading subdominant's bass with the sixth
//! above that bass in place of the fifth, where the sixth sounds at the moment and the fifth does not: ii6 beside IV,
//! ii°6 or the Neapolitan sixth beside iv. A triad whose third is in the bass stands a third and a sixth above it,
//! and the member in the bass names the inversion (Kostka, Payne and Almén 2023, p. 43); the two chords share their
//! bass and its third, and the note that sounds in place of the other names the chord at the moment.

use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::layer::{ChordName, LayerOffers};
use crate::offers::offer::pool::OfferPool;
use crate::pitch::{Tpc, pitch_class};
use crate::score::slicing::Slice;
use crate::theory::chord::Quality;
use crate::theory::label::Label;

/// Adds to the chords offered at the moment, beyond the limit on chords offered, the sixth chord that
/// `subdominant_sixth` gives for the reading of the best-scoring hypothesis within the chord offer margin.
pub fn add_sixth(offers: &mut LayerOffers, (heard, pool): (&Heard, &OfferPool), config: &OfferConfig) {
    let Some(first) = pool.within(heard, config.chord_offer_margin).next() else { return };
    let Some(reading) = heard.reading_at(first, heard.now()) else { return };
    let Some(chord) = subdominant_sixth(&reading, &heard.slices()[heard.now()]) else { return };
    if !offers.chords.contains(&chord) {
        offers.chords.push(chord);
    }
}

/// Returns, for the subdominant triad of a reading's key in root position whose bass is the lowest note of the
/// slice and whose fifth is silent there, the first-inversion triad over the same bass whose root, a sixth above
/// it, sounds in the slice. Beside other chords than the subdominant the same exchange added about as many
/// unexplained chords as acceptable ones on `tune` (round 66).
pub fn subdominant_sixth(reading: &Label, slice: &Slice) -> Option<ChordName> {
    let (root, third, fifth) = match reading.quality {
        Quality::Major => (reading.root, reading.root + 4, reading.root + 1),
        Quality::Minor => (reading.root, reading.root - 3, reading.root + 1),
        _ => return None,
    };
    let is_subdominant = reading.root == reading.reference_key().tonic - 1 && reading.inversion == 0;
    let sounds = |tpc: Tpc| slice.notes.iter().any(|note| pitch_class(note.tpc) == pitch_class(tpc));
    let lowest = slice.bass().map(|note| pitch_class(note.tpc));
    if !is_subdominant || lowest != Some(pitch_class(root)) || sounds(fifth) {
        return None;
    }
    let sixth = [root + 3, root - 4].into_iter().find(|&sixth| sounds(sixth))?;
    let quality = match (root - sixth, third - sixth) {
        (-3, 1) => Quality::Minor,
        (-3, -6) => Quality::Diminished,
        (4, 1) => Quality::Major,
        _ => return None,
    };
    Some(ChordName { root: sixth, quality, inversion: 1 })
}
