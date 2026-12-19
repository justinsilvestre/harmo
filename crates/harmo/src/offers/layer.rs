//! Readings offered one layer at a time: the keys, chords and Roman numerals of the readings offered whole.

pub mod heard;

use crate::pitch::{Tpc, tpc_name};
use crate::theory::chord::Quality;
use crate::theory::key::Key;
use crate::theory::label::{Label, inversion_figure};

/// A chord whatever its key, as the "chord" column compares it: root, quality and inversion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChordName {
    pub root: Tpc,
    pub quality: Quality,
    pub inversion: u8,
}

impl ChordName {
    pub fn of(label: &Label) -> ChordName {
        ChordName { root: label.root, quality: label.quality, inversion: label.inversion }
    }

    /// Writes the chord as its root, its quality and the figure of its inversion, such as `G Mm7 65` or `D m`.
    pub fn name(self) -> String {
        let figure = inversion_figure(self.quality, self.inversion);
        let name = format!("{} {}", tpc_name(self.root), self.quality.label());
        if figure.is_empty() { name } else { format!("{name} {figure}") }
    }
}

/// The keys, chords and numerals offered for one slice, in the order of the readings offered whole.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerOffers {
    pub keys: Vec<Key>,
    pub chords: Vec<ChordName>,
    pub numerals: Vec<Label>,
}
