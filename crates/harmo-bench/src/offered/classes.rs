//! Classes each reading offered by the listener states by what put it there, for diagnosis: why the state holds its
//! key, why a carried chord is carried, and which test bore out a past. Written into the offer sources trace
//! (`sources`) only where `HARMO_OFFER_CLASSES` is set.

use harmo::engine::model::{KeyHypothesisId, KeySegment};
use harmo::engine::search::listener::chord_kind::{ChordKind, kind_of};
use harmo::heard::Heard;
use harmo::memory::key::play::Tonicized;
use harmo::offers::evidence::notes::MomentNotes;
use harmo::offers::offer::pool::{OfferPool, member_bass};
use harmo::rules::chord::condition::change::{sounds_another_chord, states_another_chord};
use harmo::rules::chord::contradiction::states_no_chord;
use harmo::rules::key::in_play::{self, Sign, sign_of_new_key};
use harmo::rules::key::sign::{has_accidental_ahead, is_diatonic_chord};
use harmo::score::thin_texture::states_chord;
use harmo::theory::label::Label;

/// How far back the entry of a local tonic is sought, in slices.
const ENTRY_LOOKBACK: usize = 4000;

/// Whether the classes are written.
pub fn is_on() -> bool {
    std::env::var_os("HARMO_OFFER_CLASSES").is_some()
}

/// Returns the classes of a reading offered, tab-separated: the key's class, the carried chord's class, the past's
/// test, how long the holder's chord has been held, in quarter notes, the keys in play at the moment (the key
/// established, then the local tonics), how many pitch classes sound in the moment's slice, and for a past, where it
/// merged (`past_merge`).
pub fn classes(
    heard: &Heard,
    pool: &OfferPool,
    notes: &MomentNotes,
    (holder, label): (KeyHypothesisId, &Label),
) -> String {
    let Some(at_moment) = at_moment(heard, holder) else { return "-\t-\t-\t-\t-\t-".to_string() };
    let segment = heard.segment(at_moment);
    let slices = heard.slices();
    let age = slices[heard.now()].start - slices[segment.heard.start as usize].start;
    let keys = heard.keys_in_play(at_moment).map_or("-".to_string(), |keys| {
        let locals: Vec<String> = keys.play.locals.keys().map(|k| k.name()).collect();
        format!("{}/{}", keys.play.established.name(), locals.join(","))
    });
    let pitches = slices[heard.now()].notes.iter().fold(0u16, |set, n| set | 1 << n.midi.rem_euclid(12));
    format!(
        "{}\t{}\t{}\t{age:.2}\t{keys}\t{}\t{}",
        key_class(heard, (at_moment, holder), label, &segment),
        carried_class(heard, &segment),
        past_test(heard, pool, notes, (holder, label)),
        pitches.count_ones(),
        past_merge(heard, pool, (holder, label)),
    )
}

/// The hypothesis a holder grew from at the moment heard.
fn at_moment(heard: &Heard, holder: KeyHypothesisId) -> Option<KeyHypothesisId> {
    let limit = heard.first_stored_after(heard.now());
    let mut id = holder;
    while id.0 >= limit {
        id = heard.parent_of(id);
        if id == KeyHypothesisId::NONE {
            return None;
        }
    }
    Some(id)
}

/// The slice at which a hypothesis was stored.
fn slice_of(heard: &Heard, id: KeyHypothesisId) -> usize {
    let (mut low, mut high) = (0, heard.last());
    while low < high {
        let mid = (low + high) / 2;
        if heard.first_stored_after(mid) > id.0 { high = mid } else { low = mid + 1 }
    }
    low
}

/// For a past, where it merged: how far after the moment, in quarter notes; whether its chord at the moment was
/// still its chord where it merged (`within`) or had changed before (`after`); whether the history it merged into
/// heard the moment's chord, the moment's chord and key, or another chord (`same`, `samekey`, `other`); and whether
/// that history was itself a past (`nested`); on how many of the hypotheses of its path since its chord began the
/// key it names the chord in was out of play, of how many, and why it was kept there (`in`, `opening`, `common` for
/// a common chord before a sign of the key ahead, `unexplained`), with `+enters` where the key is in play at the
/// hypothesis it merged into; whether that hypothesis opens a segment or extends one, and whether its chord and
/// key are those of the past's last segment. `-` for a reading held.
fn past_merge(heard: &Heard, pool: &OfferPool, (holder, label): (KeyHypothesisId, &Label)) -> String {
    let Some(point) = pool.merged_at(holder) else { return "-".to_string() };
    let slices = heard.slices();
    let at = slice_of(heard, point);
    let after = slices[at.min(heard.last())].start - slices[heard.now()].start;
    let own = heard.segment_at(holder, heard.now()).map(|s| s.heard.start);
    let within = if own == Some(heard.segment(holder).heard.start) { "within" } else { "after" };
    let into = heard.reading_at(point, heard.now());
    let relation = match into {
        Some(into) if into == *label => "samekey",
        Some(into) if into.chord() == label.chord() => "same",
        Some(_) => "other",
        None => "none",
    };
    let nested = if pool.is_merged(point) { ":nested" } else { "" };
    let start = heard.segment_at(holder, heard.now()).map_or(0, |s| s.heard.start as usize);
    let mut path = vec![holder];
    while let Some(&last) = path.last() {
        let parent = heard.parent_of(last);
        if parent == KeyHypothesisId::NONE || slice_of(heard, parent) < start {
            break;
        }
        path.push(parent);
    }
    let holds = |h: &KeyHypothesisId| {
        heard.keys_in_play(*h).is_some_and(|k| {
            k.play.established.tonic == label.key.tonic || k.play.locals.has_tonic(label.key.tonic)
        })
    };
    let opening = |h: &KeyHypothesisId| heard.keys_in_play(*h).is_some_and(|k| k.play.opening);
    let common = |h: &KeyHypothesisId| {
        heard.keys_in_play(*h).is_some_and(|k| {
            is_diatonic_chord(label.chord(), label.key)
                && is_diatonic_chord(label.chord(), k.play.established)
                && has_accidental_ahead(k.play.established, label.key, slices, slice_of(heard, *h))
        })
    };
    let out: Vec<&KeyHypothesisId> = path.iter().filter(|h| !holds(h)).collect();
    let why = match () {
        _ if out.is_empty() => "in",
        _ if out.iter().all(|h| opening(h)) => "opening",
        _ if out.iter().all(|h| opening(h) || common(h)) => "common",
        _ => "unexplained",
    };
    let enters = if holds(&point) { "+enters" } else { "" };
    let point_segment = heard.segment(point);
    let opens = if point_segment.heard.start as usize == at { "opens" } else { "extends" };
    let past_segment = heard.segment(holder);
    let same_chord =
        if past_segment.heard.chord == point_segment.heard.chord { "samechord" } else { "newchord" };
    let pkey = if past_segment.function.key == point_segment.function.key { "samekey" } else { "otherkey" };
    let enters = format!("{enters}:{opens}:{same_chord}:{pkey}");
    format!("{after:.2}:{within}:{relation}{nested}:{}/{}:{why}{enters}", out.len(), path.len())
}

/// Why the reading's key is held: `applied` (an applied chord's goal); `opening` (an opening reading's key);
/// `held` (the key held, no other in play); `before` (the key held while a local tonic is in play); `local:SIGN:STAGE`
/// with `:anew` where the chord began before the key came in (decision 5); `none` (no key in play has its tonic). A
/// key that is in play only for the holder at the report point, not at the moment, is marked `later:`.
fn key_class(
    heard: &Heard,
    (at_moment, holder): (KeyHypothesisId, KeyHypothesisId),
    label: &Label,
    segment: &KeySegment,
) -> String {
    let now = key_class_at(heard, at_moment, label, segment);
    if !now.starts_with("none") || holder == at_moment {
        return now;
    }
    let later = key_class_at(heard, holder, label, segment);
    if later.starts_with("none") { now } else { format!("later:{later}") }
}

fn key_class_at(heard: &Heard, at_moment: KeyHypothesisId, label: &Label, segment: &KeySegment) -> String {
    let Some(keys) = heard.keys_in_play(at_moment) else { return "?".to_string() };
    let play = keys.play;
    let mode = if label.key.mode != play.established.mode && label.key.tonic == play.established.tonic {
        ":mode"
    } else {
        ""
    };
    if label.tonicized.is_some() {
        return "applied".to_string();
    }
    if label.key.tonic == play.established.tonic {
        let class = match (play.opening, play.locals.keys().next().is_some()) {
            (true, _) => "opening",
            (false, true) => "before",
            (false, false) => "held",
        };
        return format!("{class}{mode}");
    }
    if !play.locals.has_tonic(label.key.tonic) {
        let locals: Vec<String> = play.locals.keys().map(|k| k.name()).collect();
        return format!("none:{}:{}", play.established.name(), locals.join("/"));
    }
    let stage =
        play.locals.each().find(|(key, _)| key.is_some_and(|k| k.tonic == label.key.tonic)).map(|(_, s)| s);
    let entry = entry_of(heard, at_moment, label.key.tonic);
    let anew = if (segment.heard.start as usize) < slice_of(heard, entry) { ":anew" } else { "" };
    let cadence = if play.cadence_open { ":cadence" } else { "" };
    format!("local:{}:{}{anew}{cadence}", sign_at(heard, entry, label), stage_name(stage))
}

/// The earliest hypothesis on the path back from `at` that holds a local tonic on `tonic` without a break.
fn entry_of(heard: &Heard, at: KeyHypothesisId, tonic: harmo::pitch::Tpc) -> KeyHypothesisId {
    let mut entry = at;
    for _ in 0..ENTRY_LOOKBACK {
        let parent = heard.parent_of(entry);
        let holds = parent != KeyHypothesisId::NONE
            && heard.keys_in_play(parent).is_some_and(|k| k.play.locals.has_tonic(tonic));
        if !holds {
            break;
        }
        entry = parent;
    }
    entry
}

/// The sign that brought the key in at `entry`, read again from the keys in play before it.
fn sign_at(heard: &Heard, entry: KeyHypothesisId, label: &Label) -> &'static str {
    let parent = heard.parent_of(entry);
    if parent == KeyHypothesisId::NONE {
        return "first";
    }
    let (Some(before), Some(now)) = (heard.keys_in_play(parent), heard.keys_in_play(entry)) else {
        return "?";
    };
    let segment = heard.segment(entry).heard;
    let chord = in_play::Heard {
        chord: segment.chord,
        members: segment.members_heard,
        bass: segment.bass_tpc(),
        slices: heard.slices(),
        index: slice_of(heard, entry),
    };
    let sign = sign_of_new_key(before.play.established, before.play.locals.only(), now.awaited, &chord)
        .filter(|(key, _)| key.tonic == label.key.tonic)
        .map(|(_, sign)| sign);
    match sign {
        Some(Sign::Applied) => "applied",
        Some(Sign::TonicSixFour) => "six_four",
        Some(Sign::TonicAfterDominant) => "tonic_after_dominant",
        Some(Sign::Direct) => "direct",
        Some(Sign::RelativeDominant) => "relative_dominant",
        Some(Sign::Subtonic) => "subtonic",
        None if before.play.opening => "from_opening",
        None => "unread",
    }
}

fn stage_name(stage: Option<Tonicized>) -> &'static str {
    match stage {
        Some(Tonicized::No) => "no",
        Some(Tonicized::AtApplied) => "at_applied",
        Some(Tonicized::AtResolution) => "at_resolution",
        Some(Tonicized::AtSixFour) => "at_six_four",
        None => "?",
    }
}

/// Why a carried chord is carried, as the carried census reads it, with whether the notes state no chord; `-` for a
/// chord held otherwise.
fn carried_class(heard: &Heard, segment: &KeySegment) -> String {
    let (slices, index) = (heard.slices(), heard.now());
    let chord = segment.heard;
    if kind_of(&chord, slices, index) != ChordKind::Carried {
        return "-".to_string();
    }
    let at = slices[index].start;
    let near = slices.iter().filter(|s| s.start < at + 1.0 && s.start + s.duration > at - 1.0);
    let union = near.flat_map(|s| s.notes.iter()).fold(0u16, |set, n| set | 1 << n.midi.rem_euclid(12));
    let members = chord.chord.members().fold(0u16, |set, tpc| set | 1 << harmo::pitch::pitch_class(tpc));
    let outlines = states_chord(union) && union & !members != 0;
    let why = match (chord.listening.change.is_some(), states_another_chord(&slices[index], chord.chord)) {
        (true, _) => "change_in_play",
        (false, true) => "states_other_now",
        _ if sounds_another_chord(&slices[index], chord.chord) => "other_held_not_struck",
        _ if outlines => "outlined_over_time",
        _ => "no_other_chord",
    };
    format!("{why}:{}", if states_no_chord(slices, index) { "line" } else { "chord" })
}

/// For a past, which test bears it out: `notes` (its bass heard and its chord identified), `first` (the chord and
/// bass of the reading ranked first), `bassfix` (the reading ranked first over the bass heard, in
/// its key, or over the member of its chord last heard lowest where the lowest note is none: decisions 20, 21), each marked where it holds; `-` for a reading held.
fn past_test(
    heard: &Heard,
    pool: &OfferPool,
    notes: &MomentNotes,
    (holder, label): (KeyHypothesisId, &Label),
) -> String {
    if !pool.is_merged(holder) {
        return "-".to_string();
    }
    let first_read = (pool.read_hypotheses()).find(|(h, _)| !pool.is_merged(*h));
    let first = first_read.and_then(|(_, label)| label);
    let member = first_read.and_then(|(h, first)| member_bass::of(heard, h, first?));
    let same_chord = first.is_some_and(|first| first.chord() == label.chord());
    let same_bass = first.is_some_and(|first| first.bass() == label.bass());
    let other_bass = first.is_some_and(|first| Label { inversion: first.inversion, ..*label } == first);
    let tests = [
        (notes.bear_out_past(heard, holder, label), "notes"),
        (same_chord && same_bass, "first"),
        (
            other_bass && !same_bass && (notes.is_bass_heard(heard, label) || member == Some(label.bass())),
            "bassfix",
        ),
    ];
    let held: Vec<&str> = tests.iter().filter(|(holds, _)| *holds).map(|(_, name)| *name).collect();
    let held = if held.is_empty() { "none".to_string() } else { held.join("+") };
    format!("{held}|{}", notes.past_windows(heard, holder, label))
}
