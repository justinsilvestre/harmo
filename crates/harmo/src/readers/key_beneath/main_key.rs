//! The main key, which a listener takes from the tonic that opens the music and still knows after another key has settled.

use super::closes;
use super::stretch::{Stretch, extend};
use crate::theory::key::Key;
use crate::theory::label::Label;

/// The key of the opening chord, and the stretches in other keys since it last closed.
pub struct MainKey {
    /// The key on whose tonic triad the music opens, whatever key that chord is read in; `None` where it opens on another chord.
    key: Option<Key>,
    since: Vec<Stretch>,
}

impl MainKey {
    /// Takes the key of the first chord, unless it is no opening tonic: a dominant that goes to the tonic of its key, or an
    /// inverted triad read as another degree.
    pub fn opening(chords: &[Label]) -> MainKey {
        let is_opening_tonic = |first: &Label| {
            let is_upbeat = chords.get(1).is_some_and(|next| closes::is_dominant_to_tonic(first, next));
            !is_upbeat && (first.inversion == 0 || closes::is_tonic_triad(first))
        };
        MainKey {
            key: chords.first().filter(|&first| is_opening_tonic(first)).and_then(closes::triad_key),
            since: vec![],
        }
    }

    /// Hears the next chord, given the one before. Where the two close the main key, returns the stretches since it last closed.
    pub fn hear(&mut self, at: usize, (before, chord): (Option<&Label>, &Label)) -> Vec<Stretch> {
        if self.key.is_some_and(|key| key != chord.key) {
            extend(&mut self.since, at, chord.key);
        }
        let is_close = before.is_some_and(|before| closes::is_close(before, chord));
        match is_close && self.key == Some(chord.key) {
            true => std::mem::take(&mut self.since),
            false => vec![],
        }
    }
}
