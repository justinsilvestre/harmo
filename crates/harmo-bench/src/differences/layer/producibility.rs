//! Decides whether the engine could produce a label's key alone, its chord alone, and the whole label.

use crate::differences::producibility::{Gap, find_equivalent_gap, find_gap};
use crate::offer::layer::OfferLayer;
use harmo::engine::ruleset::RuleSet;
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::all_keys;
use harmo::theory::label::Label;

/// Why the engine cannot produce each layer of a label, if it cannot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayerGaps {
    pub key: Option<Gap>,
    pub chord: Option<Gap>,
    pub joint: Option<Gap>,
    /// The whole label's gap, unless the engine can produce a label that the equivalences count as the same.
    pub joint_or_equivalent: Option<Gap>,
}

impl LayerGaps {
    pub fn of(&self, layer: OfferLayer) -> Option<Gap> {
        match layer {
            OfferLayer::Key => self.key,
            OfferLayer::Chord => self.chord,
            OfferLayer::Joint => self.joint,
        }
    }
}

/// Returns why the engine cannot produce each layer of `label` on any of `slices`.
/// The key and the chord each count only the gaps that concern them alone.
pub fn find_layer_gaps(rules: &RuleSet, label: &Label, slices: &[Slice]) -> LayerGaps {
    LayerGaps {
        key: key_gap(rules, label, slices),
        chord: chord_gap(rules, label, slices),
        joint: find_gap(rules, label, slices),
        joint_or_equivalent: find_equivalent_gap(rules, label, slices),
    }
}

fn key_gap(rules: &RuleSet, label: &Label, slices: &[Slice]) -> Option<Gap> {
    if !all_keys().contains(&label.key) {
        return Some(Gap::KeyOutOfRange);
    }
    let is_proposed = |slice: &Slice| rules.key.propose(slice).contains(&label.key);
    (!slices.iter().any(is_proposed)).then_some(Gap::KeyNotProposed)
}

fn chord_gap(rules: &RuleSet, label: &Label, slices: &[Slice]) -> Option<Gap> {
    if label.quality == Quality::Other {
        return Some(Gap::UnknownQuality);
    }
    let chord = Chord::new(label.root, label.quality);
    let is_proposed =
        |index: usize| rules.chord.propose(slices, index).iter().any(|(offered, _)| *offered == chord);
    (!(0..slices.len()).any(is_proposed)).then_some(Gap::NotProposed)
}
