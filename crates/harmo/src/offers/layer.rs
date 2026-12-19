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

/// Returns the distinct values of `held` whose shortfall from `best` is within `margin`,
/// with that shortfall, smallest first and at most `count` of them.
/// A value held at negative infinity has no shortfall and is never offered.
/// Equal shortfalls keep the order of first appearance.
#[track_caller]
pub fn by_shortfall<T: PartialEq>(
    held: impl Iterator<Item = (f32, T)>,
    best: f32,
    margin: f32,
    count: usize,
) -> Vec<(T, f32)> {
    crate::engine::unscored::touched("offers by shortfall");
    let mut distinct: Vec<(T, f32)> = Vec::new();
    for (value, item) in held {
        match distinct.iter_mut().find(|(seen, _)| *seen == item) {
            Some((_, top)) => *top = top.max(value),
            None => distinct.push((item, value)),
        }
    }
    let mut ranked: Vec<(T, f32)> = distinct
        .into_iter()
        .filter(|(_, value)| value.is_finite())
        .map(|(item, value)| (item, best - value))
        .filter(|(_, shortfall)| *shortfall <= margin)
        .collect();
    ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
    ranked.truncate(count);
    ranked
}
