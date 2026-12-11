//! Round 63: adds to the keys offered at a moment the parallel minor of a major first key offered, where the notes
//! heard in the bars up to the moment sound a degree that the minor mode adds to the major scale. Moving between
//! parallel keys is not a modulation but a change of mode, or mode mixture (Kostka, Payne and Almén 2023, p. 300):
//! the tonic stays, so a passage that borrows from the minor mode may be written as borrowed chords in the major key
//! or in the parallel minor, and the minor tonic itself appears "more often in longer passages in the parallel
//! minor" (p. 362).

use crate::heard::Heard;
use crate::offers::layer::LayerOffers;
use crate::offers::offer::pool::OfferPool;
use crate::pitch::Tpc;
use crate::score::slicing::Slice;
use crate::theory::key::{Key, Mode};

/// How far before the moment, in quarter notes, a degree of the minor mode counts as heard near it: the window
/// within which the verdicts count a change of key placed at another chord as the same change. Round 63 measured
/// 4, 16 and 32 (both experts' keys offered on agreement-tune +7.26, +10.27 and +13.15 points against +8.21 at 8):
/// the gain per key added falls as the window grows, and so does the share of the keys added that are an expert's.
const MIXTURE_WINDOW: f64 = 8.0;

/// Adds to the keys offered at the moment, beyond the limit on keys offered, the parallel minor of the key of the
/// best-scoring hypothesis, where it is major and the minor mode has been heard by the moment.
pub fn add_parallel_key(offers: &mut LayerOffers, (heard, pool): (&Heard, &OfferPool)) {
    let Some(key) = parallel_key(heard, pool) else { return };
    if !offers.keys.contains(&key) {
        offers.keys.push(key);
    }
}

/// Returns the parallel minor of the best-scoring hypothesis's key at the moment, where that key is major and the
/// music from `MIXTURE_WINDOW` before the moment up to the moment itself sounds a degree that marks the minor mode.
/// Music heard after the moment is left out: a note of the other mode that has yet to sound says nothing of the
/// key a listener can hear at the moment.
///
/// A minor key's parallel major is not offered. The raised third is the only degree that minor borrows from major,
/// chiefly in the major tonic that ends a piece in minor (Kostka, Payne and Almén 2023, p. 357), and a borrowed tone
/// sounds in a passage that stays "predominantly" in the mode that borrows it (p. 381). Judged blind, the parallel
/// major offered where a minor key's raised third had sounded was wrong at 12 of 16 judgements
/// (`tools/practical/r64/causal/`).
pub fn parallel_key(heard: &Heard, pool: &OfferPool) -> Option<Key> {
    let first = *pool.hypotheses.first()?;
    let key = heard.reading_at(first, heard.now())?.key;
    if key.mode != Mode::Major {
        return None;
    }
    let moment = heard.slices()[heard.now()].start;
    let near =
        heard.slices()[..=heard.now()].iter().filter(|s| s.start + s.duration > moment - MIXTURE_WINDOW);
    sounds_minor_mode(near, key).then_some(Key::new(key.tonic, Mode::Minor))
}

/// Reports whether any of the slices sounds a degree that the minor mode adds to the scale of a major key.
pub fn sounds_minor_mode<'a>(slices: impl IntoIterator<Item = &'a Slice>, key: Key) -> bool {
    let marks = minor_marks(key);
    slices.into_iter().flat_map(|slice| &slice.notes).any(|note| marks.contains(&note.tpc))
}

/// Returns the lowered third and sixth that a major key borrows from its parallel minor (Kostka, Payne and Almén
/// 2023, p. 357).
fn minor_marks(key: Key) -> [Tpc; 2] {
    [key.tonic - 3, key.tonic - 4]
}
