//! Judges half cadences, and the half cadence that a dominant resolving to its tonic may also be heard to make.

use super::CadenceKind;
use super::chords::{
    begins_alone, cadential_dominant_key, dominant, is_cadential_six_four, is_root_triad, is_single_voice,
    submediant,
};
use super::detector::Moment;
use super::judgment::{CadenceChord, Judgment, Role};
use super::meter::{authentic_meter, is_strong_arrival};
use super::restatement::begins_restatement;
use super::rules::{ARRIVAL_METER, HALF_ARRIVAL, STANDING_ON_DOMINANT};
use super::standing::stands_on_dominant;
use super::trace::describe;
use crate::engine::model::KeySegment;
use crate::readers::Finding;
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

/// Describes how the segments heard after a dominant show it to continue: resolving to the tonic or the
/// submediant on a beat where an authentic or deceptive cadence could arrive, so that it is penultimate, or
/// gaining a seventh, a dominant arrival. A tonic on a weaker beat than the dominant, and not on a strong
/// beat, cannot be a cadential arrival, so it begins the next group rather than closing this one. So does
/// a tonic on which earlier music returns (`cadence.restated_beginning`), and a tonic or submediant heard
/// only as a single voice (`cadence.lone_arrival`): when the dominant does not otherwise continue, the
/// first such chord is returned.
fn continuation<'a>(
    moment: &Moment,
    (dominant_segment, is_neighbor): (&KeySegment, bool),
    later: &'a [KeySegment],
) -> Result<Option<&'a KeySegment>, String> {
    let slices = moment.slices;
    let key = dominant_segment.function.key;
    let mut beginning = None;
    for segment in later.iter().filter(|s| s.function.key == key) {
        let chord = segment.heard.chord;
        let is_tonic = is_root_triad(segment, key.tonic);
        let resolves = is_tonic || is_root_triad(segment, submediant(key));
        if resolves && (is_neighbor || authentic_meter(slices, segment, dominant_segment).is_some()) {
            let begins = begins_alone(slices, dominant_segment, segment)
                || (is_tonic && begins_restatement(moment, segment.heard.start as usize));
            if !begins {
                return Err(format!(
                    "resolves to {} within what is heard, so it is penultimate",
                    describe(segment)
                ));
            }
            beginning = beginning.or(Some(segment));
        } else if chord.root == dominant(key) && chord.quality == Quality::DominantSeventh {
            return Err(format!(
                "gains a seventh in {} within what is heard, a dominant arrival",
                describe(segment)
            ));
        }
    }
    Ok(beginning)
}
