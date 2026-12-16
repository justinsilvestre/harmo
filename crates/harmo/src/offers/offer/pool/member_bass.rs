//! The bass heard under a nonchord tone in the bass, for the offering of pasts in the search that holds a listener
//! state: where the lowest note at the moment is no member of the chord a history's reading names, the bass
//! heard is the member of that chord last heard lowest since the chord began (docs/design/listener-state.md, "The
//! bass, and a pedal point"; decision 21).

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::pitch::{Tpc, pitch_class};
use crate::theory::label::Label;

/// Returns the member of the chord of a history's reading (`hypothesis`, reading `label`) last heard lowest since
/// that chord began, where the lowest note at the moment is no member of it; otherwise `None`.
pub fn of(heard: &Heard, hypothesis: KeyHypothesisId, label: Label) -> Option<Tpc> {
    let (slices, now) = (heard.slices(), heard.now());
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    if member_of(slices[now].bass()?.tpc).is_some() {
        return None;
    }
    let start = heard.segment_at(hypothesis, now)?.heard.start as usize;
    let mut basses = (start..=now).rev().filter_map(|i| slices[i].bass());
    basses.find_map(|note| member_of(note.tpc))
}
