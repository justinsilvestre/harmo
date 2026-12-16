//! Whether a past's history heard in play, by the report point, the key it names the moment's chord in.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::theory::key::Key;

/// Reports whether the history of a past heard `key` in play at some slice from the moment to the report point:
/// on its own path from the moment to its last slice, or at the hypothesis it was merged into. A chord is named only
/// in a key in play (decision 22); a common chord named in a key before its sign is offered at the time only where
/// the sign has brought that key into play by the report point (decision 6). Before any key is held, every opening
/// key is in play.
pub fn is_heard(heard: &Heard, (past, point): (KeyHypothesisId, Option<KeyHypothesisId>), key: Key) -> bool {
    let after = heard.first_stored_after(heard.now());
    let holds = |h: KeyHypothesisId| {
        heard.keys_in_play(h).is_none_or(|keys| keys.play.opening || keys.play.holds(key))
    };
    if point.is_some_and(holds) {
        return true;
    }
    let mut at = past;
    loop {
        if holds(at) {
            return true;
        }
        if at.0 < after {
            return false;
        }
        at = heard.parent_of(at);
        if at == KeyHypothesisId::NONE {
            return false;
        }
    }
}
