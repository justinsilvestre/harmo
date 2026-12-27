//! Whether a past's history heard in play, by the report point, the key it names the moment's chord in.

use super::futures::{InPlay, Tonics};
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::theory::key::Key;

/// Reports whether the history of a state heard `key` in play, or which keys it heard in play instead, at some slice from the moment to the report point, on
/// its own path from the moment to its last slice. A chord is named only
/// in a key in play (decision 22); a common chord named in a key before its sign is offered at the time only where
/// the sign has brought that key into play by the report point (decision 6). Before any key is held, every opening
/// key is in play.
pub fn heard_in_play(heard: &Heard, past: KeyHypothesisId, key: Key) -> InPlay {
    let after = heard.first_stored_after(heard.now());
    let mut tonics = Tonics::default();
    let mut at = past;
    loop {
        tonics = tonics.with(Tonics::in_play(heard, at));
        if tonics.holds(key.tonic) {
            return Ok(());
        }
        if at.0 < after {
            return Err(tonics);
        }
        at = heard.parent_of(at);
        if at == KeyHypothesisId::NONE {
            return Err(tonics);
        }
    }
}
