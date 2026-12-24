//! Judges half cadences, and the half cadence that a dominant resolving to its tonic may also be heard to make.

use super::CadenceKind;
use super::chords::{
    begins_alone, cadential_dominant_key, dominant, is_cadential_six_four, is_root_triad, is_single_voice,
    is_stated_over_root, submediant,
};
use super::detector::Moment;
use super::judgment::{CadenceChord, Judgment, Role};
use super::meter::{authentic_meter, is_strong_arrival};
use super::restatement::begins_restatement;
use super::rules::{ARRIVAL_METER, HALF_ARRIVAL, STANDING_ON_DOMINANT};
use super::standing::{prolongs_dominant, stands_on_dominant};
use super::trace::describe;
use crate::engine::model::KeySegment;
use crate::readers::Finding;
use crate::rules::key::group_boundary::begins_group;
use crate::score::slicing::Slice;
use crate::theory::chord::Quality;
use crate::theory::key::Key;

/// `cadence.half_arrival` and `cadence.arrival_meter`. Fails with `None` when the arrival is no dominant
/// of its key at all, and otherwise with what the rule that rejected it found.
pub(super) fn half(
    moment: &Moment,
    arrival: &KeySegment,
    before: &[KeySegment],
) -> Result<Judgment, Option<Finding>> {
    let key = arrival.function.key;
    if arrival.function.tonicized.is_some() || arrival.heard.chord.root != dominant(key) {
        return Err(None);
    }
    let rejected =
        |found: &str| Some(Finding::new(HALF_ARRIVAL.id, format!("{}: {found}", describe(arrival))));
    match arrival.heard.chord.quality {
        Quality::Major => {}
        Quality::DominantSeventh => return Err(rejected("a seventh as it arrives, a dominant arrival")),
        _ => return Err(rejected("not a major triad")),
    }
    if arrival.heard.bass_tpc() != arrival.heard.chord.root {
        return Err(rejected("inverted"));
    }
    if is_single_voice(moment.slices, arrival) {
        return Err(rejected("a single voice, one note at a time, which states no dominant harmony"));
    }
    if let Some(earlier) = before.last().filter(|s| is_dominant_harmony(s, key)) {
        let found = format!("the dominant already sounds before it, in {}", describe(earlier));
        return Err(rejected(&found));
    }
    if moment.index > 0 && stands_on_dominant(moment, moment.index - 1, key) {
        let found = format!("{}: a return of the dominant in a standing on the dominant", describe(arrival));
        return Err(Some(Finding::new(STANDING_ON_DOMINANT.id, found)));
    }
    let is_neighbor = before.last().is_some_and(|s| s.function.key == key && is_root_triad(s, key.tonic));
    let later = &moment.segments[moment.index + 1..];
    let beginning = continuation(moment, (arrival, is_neighbor), later).map_err(|found| rejected(&found))?;
    let (onset, preceding, six_four) = onset(before, arrival, key).ok_or(None)?;
    if !is_strong_arrival(moment.slices, onset, preceding) {
        let name = if six_four.is_some() { "the six-four" } else { "the arrival" };
        let found = format!("{name} begins on a beat no stronger than the chord before it");
        return Err(Some(Finding::new(ARRIVAL_METER.id, found)));
    }
    let mut judgment = half_judgment(key, preceding, six_four, arrival);
    judgment.chords.extend(beginning.map(|&segment| CadenceChord { role: Role::Beginning, segment }));
    Ok(judgment)
}

/// Returns the half cadence that the dominant of an authentic cadence may instead have made, given the
/// segments before the authentic cadence's arrival: when the dominant first sounded as a root-position
/// triad on a strong enough beat, before resolving or gaining a seventh, it may have ended a phrase,
/// with a new phrase beginning on the tonic.
pub(super) fn closing_dominant(slices: &[Slice], before: &[KeySegment], key: Key) -> Option<Judgment> {
    let group = before.iter().rev().take_while(|s| cadential_dominant_key(s, slices) == Some(key)).count();
    let start = before.len().checked_sub(group)?;
    let first = before.get(start)?;
    if first.heard.chord.quality != Quality::Major {
        return None;
    }
    let (onset, preceding, six_four) = onset(&before[..start], first, key)?;
    is_strong_arrival(slices, onset, preceding).then(|| half_judgment(key, preceding, six_four, first))
}

/// Returns where a half cadence on `arrival` begins in the meter (the cadential six-four, if one delays
/// it), the chord before that, and the six-four.
fn onset<'a>(
    before: &'a [KeySegment],
    arrival: &'a KeySegment,
    key: Key,
) -> Option<(&'a KeySegment, &'a KeySegment, Option<&'a KeySegment>)> {
    match before {
        [.., preceding, six_four] if is_cadential_six_four(six_four, key) => {
            Some((six_four, preceding, Some(six_four)))
        }
        [.., preceding] => Some((arrival, preceding, None)),
        [] => None,
    }
}

fn half_judgment(
    key: Key,
    preceding: &KeySegment,
    six_four: Option<&KeySegment>,
    arrival: &KeySegment,
) -> Judgment {
    let read = [
        (Role::Preceding, Some(preceding)),
        (Role::CadentialSixFour, six_four),
        (Role::Arrival, Some(arrival)),
    ];
    Judgment::new(CadenceKind::Half, key, &read)
}

/// Returns whether the segment is the dominant triad or seventh chord of `key`, in any inversion and not
/// heard as an applied chord.
fn is_dominant_harmony(segment: &KeySegment, key: Key) -> bool {
    let chord = segment.heard.chord;
    segment.function.key == key
        && segment.function.tonicized.is_none()
        && chord.root == dominant(key)
        && matches!(chord.quality, Quality::Major | Quality::DominantSeventh)
}

/// Describes how the chord that ends the harmony of a dominant shows the dominant to be penultimate and not final: the
/// tonic, or the submediant of the key, in root position and stated by the notes, on a beat where an authentic or deceptive
/// cadence could arrive. The dominant's own seventh chord, and any other chord that prolongs it, are read past, since "the
/// dominant triad may acquire a dissonant seventh or become inverted" after its arrival without weakening the cadence
/// (Caplin 2024, p. 23, n. 70). Any other chord leaves it open whether the dominant ended a group. A tonic on a weaker beat
/// than the dominant, and not on a strong beat, cannot be a cadential arrival, so it begins the next group rather than
/// closing this one.
///
/// The chord belongs to the next group, and so leaves the half cadence standing, where a fermata ends before it, where a new
/// group is heard to begin on it (`group_boundary::begins_group`), where earlier music returns on it
/// (`cadence.restated_beginning`), and where it is heard only as a single voice (`cadence.lone_arrival`). It is then
/// returned.
pub(super) fn continuation<'a>(
    moment: &Moment,
    (dominant_segment, is_neighbor): (&KeySegment, bool),
    later: &'a [KeySegment],
) -> Result<Option<&'a KeySegment>, String> {
    let slices = moment.slices;
    let key = dominant_segment.function.key;
    let Some(next) = later.iter().find(|segment| !prolongs_dominant(segment, key)) else {
        return Ok(None);
    };
    let is_tonic = is_root_triad(next, key.tonic);
    let resolves = is_tonic || next.function.key == key && is_root_triad(next, submediant(key));
    if !resolves || !is_neighbor && authentic_meter(slices, next, dominant_segment).is_none() {
        return Ok(None);
    }
    let begins = is_in_next_group(slices, dominant_segment, next)
        || begins_alone(slices, dominant_segment, next)
        || is_tonic && begins_restatement(moment, next.heard.start as usize);
    if begins {
        return Ok(Some(next));
    }
    if !is_stated_over_root(slices, next) {
        return Ok(None);
    }
    Err(format!("resolves to {} within what is heard, so it is penultimate", describe(next)))
}

/// Returns whether a chord after a dominant belongs to the next group: a fermata ends before it, or a new group is heard to
/// begin on it (`group_boundary::begins_group`).
pub(super) fn is_in_next_group(slices: &[Slice], dominant: &KeySegment, next: &KeySegment) -> bool {
    let (from, to) = (dominant.heard.start as usize, next.heard.start as usize);
    slices[to].phrase > slices[from].phrase || begins_group(slices, to)
}
