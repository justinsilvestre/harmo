//! A trial of the bass heard where the lowest note is a nonchord tone, for the offering of pasts in the search that
//! holds a listener state. It is off unless `HARMO_TRIAL_MEMBER_BASS` is set, and then lets a past whose chord the
//! reading ranked first names be borne out over the member of that chord last heard lowest since it began, where the
//! lowest note at the moment is no member of it. The value `key` asks also that the past name the chord in the key
//! of the reading ranked first, and a value ending in `step` that the bass move by step from that member to the
//! moment. With `HARMO_LISTENER_FIRES` naming `member_bass`, each past it bears out is printed as
//! `FIRE member_bass AT REPORTED KEY`.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::pitch::{Tpc, pitch_class};
use crate::theory::label::Label;
use std::sync::OnceLock;

/// What the trial bears out at a moment: the member of the first reading's chord last heard lowest, and its key.
#[derive(Clone, Copy)]
pub struct MemberBass {
    member: Tpc,
    key: crate::theory::key::Key,
}

/// Returns the member of the chord of the reading ranked first (`first`, reading `label`) last heard lowest since
/// that chord began, where the lowest note at the moment is no member of it; `None` while the trial is off.
pub fn of(heard: &Heard, first: KeyHypothesisId, label: Label) -> Option<MemberBass> {
    let setting = setting().as_deref()?;
    let (slices, now) = (heard.slices(), heard.now());
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    if member_of(slices[now].bass()?.tpc).is_some() {
        return None;
    }
    let start = heard.segment_at(first, now)?.heard.start as usize;
    let basses: Vec<Tpc> = (start..=now).rev().filter_map(|i| slices[i].bass()).map(|n| n.tpc).collect();
    let at = basses.iter().position(|&tpc| member_of(tpc).is_some())?;
    if setting.ends_with("step") && !basses[..=at].windows(2).all(|pair| is_step(pair[0], pair[1])) {
        return None;
    }
    Some(MemberBass { member: member_of(basses[at])?, key: label.key })
}

/// Reports whether the trial bears out a past's reading of the moment over the member found by `of`.
pub fn bears_out(heard: &Heard, member_bass: Option<MemberBass>, label: &Label) -> bool {
    let Some(found) = member_bass else { return false };
    let same_key = !setting().as_deref().is_some_and(|s| s.starts_with("key")) || found.key == label.key;
    let fires = found.member == label.bass() && same_key;
    if fires && traced() {
        let slices = heard.slices();
        eprintln!(
            "FIRE member_bass {} {} {}",
            slices[heard.now()].start,
            slices[heard.last()].start,
            label.key.name()
        );
    }
    fires
}

/// Reports whether two notes are a step apart, or the same pitch class.
fn is_step(a: Tpc, b: Tpc) -> bool {
    let distance = (pitch_class(a) as i32 - pitch_class(b) as i32).rem_euclid(12);
    distance.min(12 - distance) <= 2
}

fn setting() -> &'static Option<String> {
    static SETTING: OnceLock<Option<String>> = OnceLock::new();
    SETTING.get_or_init(|| std::env::var("HARMO_TRIAL_MEMBER_BASS").ok())
}

fn traced() -> bool {
    static TRACED: OnceLock<bool> = OnceLock::new();
    *TRACED.get_or_init(|| {
        std::env::var("HARMO_LISTENER_FIRES").is_ok_and(|v| v.split(',').any(|kind| kind == "member_bass"))
    })
}
