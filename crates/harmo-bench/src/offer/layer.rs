//! The lists in which the bench offers readings and looks for an analyst's:
//! keys and chords offered one layer at a time (see `layer_offers`),
//! and whole readings offered together in the joint list.
//! Every measure that judges a reading by these lists takes them from here,
//! so that a further layer of the search needs adding in one place.

use harmo::offers::layer::{ChordName, LayerOffers};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo::theory::label::matching::{feature_matches, is_exact_match};

/// The index of "chord" in the flags of `feature_matches`.
const CHORD: usize = 6;

/// A list of offered readings, named for the part of a reading that it compares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OfferLayer {
    /// Keys, as they are offered by layer.
    Key,
    /// Chords (root, quality and inversion, whatever the key), as they are offered by layer.
    Chord,
    /// Whole readings, compared on the whole label, as the joint list offers them.
    Joint,
}

/// Every list, in the order in which measures report them.
pub const OFFER_LAYERS: [OfferLayer; 3] = [OfferLayer::Joint, OfferLayer::Key, OfferLayer::Chord];

/// One list's part of a reading.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LayerReading {
    Key(Key),
    Chord(ChordName),
    Whole(Label),
}

impl OfferLayer {
    /// The name by which tables call the list.
    pub fn name(self) -> &'static str {
        match self {
            OfferLayer::Key => "key",
            OfferLayer::Chord => "chord",
            OfferLayer::Joint => "joint list",
        }
    }

    /// The name of what the list compares, as run records store it.
    pub fn feature(self) -> &'static str {
        match self {
            OfferLayer::Joint => "whole",
            layer => layer.name(),
        }
    }

    /// Returns the test of whether two labels give the same reading in the list.
    pub fn same_reading(self) -> fn(&Label, &Label) -> bool {
        match self {
            OfferLayer::Key => |a, b| a.key == b.key,
            OfferLayer::Chord => |a, b| feature_matches(a, b)[CHORD],
            OfferLayer::Joint => is_exact_match,
        }
    }

    /// Reports whether two labels give the same reading in the list.
    pub fn is_same(self, a: &Label, b: &Label) -> bool {
        self.same_reading()(a, b)
    }

    /// Returns the label's part that the list compares.
    pub fn reading_of(self, label: &Label) -> LayerReading {
        match self {
            OfferLayer::Key => LayerReading::Key(label.key),
            OfferLayer::Chord => LayerReading::Chord(ChordName::of(label)),
            OfferLayer::Joint => LayerReading::Whole(*label),
        }
    }

    /// Reports whether the label's reading is offered,
    /// given the joint list of whole readings and the readings offered by layer.
    pub fn is_offered(self, (joint, by_layer): (&[Label], &LayerOffers), label: &Label) -> bool {
        match self {
            OfferLayer::Key => by_layer.keys.contains(&label.key),
            OfferLayer::Chord => by_layer.chords.contains(&ChordName::of(label)),
            OfferLayer::Joint => joint.iter().any(|offered| is_exact_match(offered, label)),
        }
    }
}

impl LayerReading {
    /// Reports whether the label gives this reading.
    pub fn matches(&self, label: &Label) -> bool {
        match self {
            LayerReading::Key(key) => *key == label.key,
            LayerReading::Chord(chord) => *chord == ChordName::of(label),
            LayerReading::Whole(whole) => is_exact_match(whole, label),
        }
    }
}
