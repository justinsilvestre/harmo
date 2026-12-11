//! Offers, beside a first reading offered alone once the moment has settled, the key in which the same chord was
//! heard at the time: the best reading of the first reading's chord, with its inversion, in another key or
//! tonicization, among those offered two quarter notes after the moment, where the readings offered once settled
//! no longer hold it. Music heard since may lead the listener to hear a passage in a new key, but the key in
//! which they first heard a chord remains a way of hearing it: where a passage tonicizes or modulates is "not
//! clearly defined" (Kostka, Payne and Almén 2023, p. 298). The search revises an earlier hearing as a listener
//! reinterprets what they heard (Temperley 2001, pp. 206–207), and keeps only the interpretations so far that
//! hear the music since best, so the key heard at the time can drop out even where it is an expert's.
//! Only what is offered changes: the search, the reading ranked first at the end and the reading at the time
//! stay the same.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::label_relation::label_relation;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_holders;
use crate::theory::label::Label;

/// Returns the best reading of `first`'s chord in another key among the readings offered `config.recall_lag`
/// quarter notes after the moment, where readings are offered later than that and `first` is offered alone. A
/// reading that the change of key placed at another chord offered then is not recalled: beside a first reading that
/// stands alone, that rule offers only a key reached since the moment, which it offers itself once settled.
pub fn recalled_key_reading(
    heard: &Heard,
    config: &OfferConfig,
    first: &Label,
) -> Option<(KeyHypothesisId, Label)> {
    let without_pivot = config.without_pivot_rules();
    offered_at_the_time(heard, &without_pivot)?
        .into_iter()
        .find(|(_, label)| is_same_chord_in_another_key(label, first))
}

/// Returns the readings offered `config.recall_lag` quarter notes after the moment, best first, each with its
/// holder, where readings are offered later than that.
pub(crate) fn offered_at_the_time(
    heard: &Heard,
    config: &OfferConfig,
) -> Option<Vec<(KeyHypothesisId, Label)>> {
    let then = heard.earlier(config.recall_lag?);
    let pool = OfferPool::heard(&then)?;
    let held_only = config.merged_offers.map(|_| 0);
    let at_the_time = OfferConfig { recall_lag: None, merged_offers: held_only, ..config.clone() };
    Some(offered_holders(&then, &pool, &at_the_time))
}

/// Reports whether a reading names the same chord, with the same bass, as `first` in another key or
/// tonicization.
fn is_same_chord_in_another_key(label: &Label, first: &Label) -> bool {
    label != first && label_relation(label, first).0 == "key"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::Key;

    /// The major triad on `root` in root position, in the major key on `tonic`.
    fn triad(tonic: &str, root: &str) -> Label {
        let key = Key::parse(tonic, "major").unwrap();
        let root = tpc_from_name(root).unwrap();
        Label::new(key, None, Chord::new(root, Quality::Major), root)
    }

    #[test]
    fn the_same_chord_in_another_key_is_recalled() {
        assert!(is_same_chord_in_another_key(&triad("G", "C"), &triad("C", "C")));
    }

    #[test]
    fn another_chord_in_the_same_key_is_not_recalled() {
        assert!(!is_same_chord_in_another_key(&triad("C", "F"), &triad("C", "C")));
    }

    #[test]
    fn another_chord_in_another_key_is_not_recalled() {
        assert!(!is_same_chord_in_another_key(&triad("G", "D"), &triad("C", "C")));
    }
}
