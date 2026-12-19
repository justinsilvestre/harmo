//! The key status in the search that holds a listener state: the key is **open** where the readings offered for
//! the moment hold more than one key (an opening reading not yet settled, a local tonic held within a key, distinct
//! keys held), and **settled** otherwise. The rival key is the other key so offered. What the states hold decides
//! it (docs/design/listener-state.md, "What the model leaves to score").

use super::{KeyRival, KeyStatus};
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_holders;

/// Returns the key status of the slice heard now from the readings offered for it under `config`.
pub fn key_status_by_states(heard: &Heard, config: &OfferConfig) -> Option<KeyStatus> {
    let pool = OfferPool::for_offers(heard, config)?;
    let offered = offered_holders(heard, &pool, config);
    let &(leader, first) = offered.first()?;
    let rival = offered
        .iter()
        .find(|(_, label)| label.key != first.key)
        .map(|&(hypothesis, reading)| KeyRival { hypothesis, reading });
    Some(KeyStatus { leader, rival })
}
