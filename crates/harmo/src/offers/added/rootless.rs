//! Round 62: adds to the chords offered at a moment the other spelling of the dominant function where the leading
//! reading's notes allow both: the leading-tone triad beside a dominant seventh whose root is silent, and the
//! dominant seventh over the same bass beside a leading-tone triad, whose dominant root is silent too. A leading-tone
//! triad can be heard as a dominant seventh without its root (Burstein and Straus 2016, ch. 13; Kostka, Payne and
//! Almén 2023, ch. 7), and the bench credits either label against the other where the root is silent.

use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::layer::{ChordName, LayerOffers};
use crate::offers::offer::pool::OfferPool;
use crate::pitch::pitch_class;
use crate::score::slicing::Slice;
use crate::theory::chord::Quality;
use crate::theory::label::Label;

/// Adds to the chords offered at the moment, beyond the limit on chords offered, the other spelling of the
/// dominant function of the best-scoring hypothesis within the chord offer margin, where its reading is the
/// dominant seventh of its key, not in root position, or the leading-tone triad, and the dominant's root is
/// silent at the moment.
pub fn add_rootless(offers: &mut LayerOffers, (heard, pool): (&Heard, &OfferPool), config: &OfferConfig) {
    let Some(first) = pool.within(heard, config.chord_offer_margin).next() else { return };
    let Some(reading) = heard.reading_at(first, heard.now()) else { return };
    let Some(chord) = rootless_spelling(&reading, &heard.slices()[heard.now()]) else { return };
    if !offers.chords.contains(&chord) {
        offers.chords.push(chord);
    }
}

/// Returns the other spelling of a dominant seventh, not in root position, or of a leading-tone triad, over the
/// same bass, where the dominant's root does not sound in the slice.
pub fn rootless_spelling(reading: &Label, slice: &Slice) -> Option<ChordName> {
    let tonic = reading.reference_key().tonic;
    let dominant_root = match reading.quality {
        Quality::DominantSeventh if reading.root == tonic + 1 && reading.inversion > 0 => reading.root,
        Quality::Diminished if reading.root == tonic + 5 => reading.root - 4,
        _ => return None,
    };
    if slice.notes.iter().any(|note| pitch_class(note.tpc) == pitch_class(dominant_root)) {
        return None;
    }
    Some(match reading.quality {
        Quality::DominantSeventh => ChordName {
            root: reading.root + 4,
            quality: Quality::Diminished,
            inversion: reading.inversion - 1,
        },
        _ => ChordName {
            root: dominant_root,
            quality: Quality::DominantSeventh,
            inversion: reading.inversion + 1,
        },
    })
}
