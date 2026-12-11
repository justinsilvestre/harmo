//! Round 62: adds to the chords offered at a moment the triad of the leading seventh chord, over the same bass,
//! where its seventh is silent at the moment. A seventh that sounds for only part of a chord may be labelled as a
//! chord member or as a nonchord tone (Kostka, Payne and Almén 2023, pp. 219, 247), and where it is silent the
//! triad fits the notes sounding.

use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::layer::{ChordName, LayerOffers};
use crate::offers::offer::pool::OfferPool;
use crate::pitch::pitch_class;
use crate::score::slicing::Slice;
use crate::theory::label::Label;

/// Adds to the chords offered at the moment, beyond the limit on chords offered, the triad of the best-scoring
/// hypothesis's seventh chord within the chord offer margin, where its seventh is silent at the moment.
pub fn add_triad(offers: &mut LayerOffers, (heard, pool): (&Heard, &OfferPool), config: &OfferConfig) {
    let Some(first) = pool.within(heard, config.chord_offer_margin).next() else { return };
    let Some(reading) = heard.reading_at(first, heard.now()) else { return };
    let Some(chord) = triad_without_seventh(&reading, &heard.slices()[heard.now()]) else { return };
    if !offers.chords.contains(&chord) {
        offers.chords.push(chord);
    }
}

/// Returns the triad of a seventh chord over the same bass, where the seventh does not sound in the slice and is
/// not the chord's bass.
pub fn triad_without_seventh(reading: &Label, slice: &Slice) -> Option<ChordName> {
    let triad = reading.quality.triad()?;
    let seventh = reading.chord().members().nth(3)?;
    let sounds = slice.notes.iter().any(|note| pitch_class(note.tpc) == pitch_class(seventh));
    (!sounds && reading.inversion < 3).then_some(ChordName {
        root: reading.root,
        quality: triad,
        inversion: reading.inversion,
    })
}
