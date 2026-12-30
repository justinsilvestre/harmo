//! Judges whether a key segment that opens completes a cadence, by the rules in `rules`.

use super::CadenceKind;
use super::chords::{
    MINOR_SEVENTH, begins_alone, cadential_dominant_key, dominant as dominant_of, is_cadential_six_four,
    is_perfect, is_root_triad, settled, submediant,
};
use super::half::{closing_dominant, half};
use super::judgment::{Judgment, Role};
use super::meter::{authentic_meter, is_strong_arrival};
use super::reader::Arrival;
use super::restatement::{begins_restatement, ends_under_fermata};
use super::rules::{
    APPROACH_IN_KEY, ARRIVAL_METER, AUTHENTIC_ARRIVAL, CADENTIAL_DOMINANT, LONE_ARRIVAL, PROLONGED_TONIC,
    RESTATED_BEGINNING, STANDING_ON_DOMINANT,
};
use super::standing::stands_on_dominant;
use super::trace::describe;
use crate::engine::model::{Function, KeySegment};
use crate::readers::Finding;
use crate::score::slicing::Slice;
use crate::theory::chord::Quality;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};

/// How far past an arrival the listener hears what follows it, such as the end of a fermata, in quarter notes.
pub(crate) const HEARD_AHEAD: f64 = 2.0;

/// What `cadence.lone_arrival` finds of a chord after a dominant triad that sounds as a single voice.
pub(super) const LONE_BEGINNING: &str = "a single voice, one note at a time, which begins the next group";

/// A moment at which a segment opens, in a reading's segments as heard by the time the reading is read.
pub struct Moment<'a> {
    /// The reading's segments in time order, ending with the latest it holds when it is read.
    pub segments: &'a [KeySegment],
    /// The index in `segments` of the segment that opens at the moment.
    pub index: usize,
    pub slices: &'a [Slice],
    /// The time up to which the listener has heard the music when the moment is judged. The segments end
    /// with what is heard ahead of the moment; a reading that later music may revise hears further.
    pub heard_until: f64,
    /// The reading's cadences as first heard, before `cadence.restated_beginning` applies, in order.
    /// Music that returns from one of them restates an ending, not a beginning.
    pub endings: &'a [Arrival],
}

/// Returns the judgment that the segment opening at the moment completes a cadence, if it does.
pub fn detect(moment: &Moment) -> Option<Judgment> {
    judged(moment).ok()
}

/// Returns the judgment that the segment opening at the moment completes a cadence, or else what the rule
/// that rejected it found: for an arrival after a cadential dominant, why it is no authentic or deceptive
/// cadence; for a dominant, why it is no half cadence; for any other chord, that neither applies.
pub fn judge(moment: &Moment) -> Result<Judgment, Finding> {
    let (before, arrival) = (&moment.segments[..moment.index], &moment.segments[moment.index]);
    judged(moment).map_err(|why| why.unwrap_or_else(|| no_candidate(before.last(), arrival)))
}

/// Judges the moment as `judge` does. Fails with `None` when the chords are no candidate for any cadence, as most are not,
/// so that what is found of them is put in words only where it is asked for.
fn judged(moment: &Moment) -> Result<Judgment, Option<Finding>> {
    let arrival = &moment.segments[moment.index];
    let before = &moment.segments[..moment.index];
    let authentic = authentic_or_deceptive(moment, arrival, before);
    if let Ok(judgment) = authentic {
        return Ok(judgment);
    }
    match (authentic, half(moment, arrival, before)) {
        (_, Ok(judgment)) => Ok(judgment),
        (Err(Some(why)), _) => Err(Some(why)),
        (_, Err(why)) => Err(why),
    }
}

/// Whether `may_be_authentic` may hold, by what the two chords are, whenever they began: the chord before is a dominant, with or
/// without its seventh, of the key in which the arrival is the tonic.
pub(super) fn are_dominant_and_tonic(before: &KeySegment, arrival: &KeySegment) -> bool {
    let (chord, key) = (before.heard.chord, arrival.function.key);
    arrival.function.tonicized.is_none()
        && is_root_triad(arrival, key.tonic)
        && chord.root == dominant_of(key)
        && matches!(chord.quality, Quality::Major | Quality::DominantSeventh)
}

/// Whether the moment may complete an authentic cadence as the last of a reading's chords, by what the rules ask of it and of
/// the chord before it alone. Where it may not, `detect` finds none, whatever chords come earlier.
pub(super) fn may_be_authentic(slices: &[Slice], dominant: &KeySegment, arrival: &KeySegment) -> bool {
    if !are_dominant_and_tonic(dominant, arrival) {
        return false;
    }
    let segments = [*dominant, *arrival];
    let moment = Moment { segments: &segments, index: 1, slices, heard_until: f64::INFINITY, endings: &[] };
    confirmed_key(&moment, dominant, arrival).is_some_and(|(key, _)| {
        arrival.function.key == key
            && authentic_meter(slices, arrival, &settled(dominant, slices)).is_some()
            && !begins_alone(slices, dominant, arrival)
    })
}

/// Returns the key that the chord before the arrival would confirm as its dominant, if it can be one, and whether the music
/// arrives in a new key there (`key_arrived_in`).
fn confirmed_key(moment: &Moment, dominant: &KeySegment, arrival: &KeySegment) -> Option<(Key, bool)> {
    match cadential_dominant_key(dominant, moment.slices) {
        Some(own) => Some((own, false)),
        None => key_arrived_in(moment, dominant, arrival).map(|new| (new, true)),
    }
}

/// `cadence.cadential_dominant`, `cadence.prolonged_tonic`, `cadence.approach_in_key`,
/// `cadence.lone_arrival`, `cadence.authentic_arrival`, `cadence.suspended_arrival`, `cadence.melodic_closure`,
/// `cadence.deceptive_arrival` and `cadence.arrival_meter`. Fails with `None` when no cadential dominant
/// precedes the arrival, and otherwise with what the rule that rejected it found.
fn authentic_or_deceptive(
    moment: &Moment,
    arrival: &KeySegment,
    before: &[KeySegment],
) -> Result<Judgment, Option<Finding>> {
    let (dominant, earlier) = before.split_last().ok_or(None)?;
    let (key, is_new) = confirmed_key(moment, dominant, arrival).ok_or(None)?;
    let dominant = &settled(dominant, moment.slices);
    let reject = |rule: &'static str, found: String| Err(Some(Finding::new(rule, found)));
    let prolongs = |s: &&KeySegment| (is_new || s.function.key == key) && is_root_triad(s, key.tonic);
    if let Some(tonic) =
        earlier.last().filter(prolongs).filter(|_| !closes_under_fermata(moment, arrival, key))
    {
        return reject(
            PROLONGED_TONIC.id,
            format!("{} before the dominant: the dominant prolongs it", describe(tonic)),
        );
    }
    if authentic_meter(moment.slices, arrival, dominant).is_none() {
        return reject(ARRIVAL_METER.id, "the arrival begins on a weaker beat than the dominant".into());
    }
    if arrival.function.key != key || arrival.function.tonicized.is_some() {
        let found = format!("{}, not in {} as its dominant is", describe(arrival), key.name());
        return reject(AUTHENTIC_ARRIVAL.id, found);
    }
    if begins_alone(moment.slices, dominant, arrival) {
        let found = format!("{}, after a dominant triad: {LONE_BEGINNING}", describe(arrival));
        return reject(LONE_ARRIVAL.id, found);
    }
    if stands_on_dominant(moment, moment.index - 1, key) {
        let found = format!("{}: its dominant prolongs a half cadence heard before", describe(arrival));
        return reject(STANDING_ON_DOMINANT.id, found);
    }
    let (preceding, six_four) = match earlier {
        [.., preceding, six_four] if is_cadential_six_four(six_four, key) => {
            (Some(preceding), Some(six_four))
        }
        [six_four] if is_cadential_six_four(six_four, key) => (None, Some(six_four)),
        _ => (earlier.last(), None),
    };
    let belongs = |s: &KeySegment| s.function.key == key || is_new && is_diatonic(s.heard.chord, key);
    if let Some(approach) = preceding.filter(|s| !belongs(s)) {
        return reject(APPROACH_IN_KEY.id, format!("the dominant approached from {}", describe(approach)));
    }
    let resolution = suspended_resolution(moment, arrival, key);
    let read = [
        (Role::Preceding, preceding),
        (Role::CadentialSixFour, six_four),
        (Role::Dominant, Some(dominant)),
        (Role::Arrival, Some(arrival)),
        (Role::Resolution, resolution),
    ];
    if is_root_triad(arrival, key.tonic) || resolution.is_some() {
        if begins_after_triad(moment, dominant, arrival) {
            let found =
                format!("{}, after a dominant triad, restates music that began a phrase", describe(arrival));
            return reject(RESTATED_BEGINNING.id, found);
        }
        let closing = resolution.unwrap_or(arrival);
        let kind = if is_perfect(moment.slices, closing, key) { CadenceKind::Pac } else { CadenceKind::Iac };
        let alternatives = closing_dominant(moment.slices, before, key).into_iter().collect();
        return Ok(Judgment { alternatives, ..Judgment::new(kind, key, &read) });
    }
    if is_root_triad(arrival, submediant(key)) {
        return Ok(Judgment::new(CadenceKind::Deceptive, key, &read));
    }
    let found = format!(
        "{}, neither the tonic nor the submediant of {} in root position",
        describe(arrival),
        key.name()
    );
    reject(AUTHENTIC_ARRIVAL.id, found)
}

/// Returns the key in which the music arrives where the dominant of the old key's dominant (V/V) moves to a tonic of
/// its own, if the arrival could end a phrase as a half cadence of the old key: the same arrival is then heard as an
/// authentic cadence in the new key. It could not where, within what is heard, it gains a seventh or goes on to the
/// old key's tonic, and so is itself penultimate.
fn key_arrived_in(moment: &Moment, dominant: &KeySegment, arrival: &KeySegment) -> Option<Key> {
    let (old, new) = (dominant.function.key, dominant.function.tonicized?);
    let named_in_new = KeySegment { function: Function::diatonic(arrival.function.key), ..*dominant };
    let key = cadential_dominant_key(&named_in_new, moment.slices)?;
    let arrives = &moment.slices[arrival.heard.start as usize];
    let sounds_seventh =
        arrives.notes.iter().any(|note| note.tpc == arrival.heard.chord.root + MINOR_SEVENTH);
    let is_goal = arrival.heard.chord.quality == Quality::Major
        && !sounds_seventh
        && is_root_triad(arrival, dominant_of(old))
        && is_strong_arrival(moment.slices, arrival, dominant);
    let goes_on = |s: &KeySegment| {
        let chord = s.heard.chord;
        chord.root == dominant_of(old) && chord.quality == Quality::DominantSeventh
            || is_root_triad(s, old.tonic)
    };
    let later = &moment.segments[moment.index + 1..];
    let is_named_after_its_triad = key.tonic == new.tonic && key.mode == Mode::Major;
    (is_named_after_its_triad && is_goal && !later.iter().any(goes_on)).then_some(key)
}

/// Returns the root-position tonic triad that follows the arrival within what is heard, when the arrival
/// brings the tonic in the bass under other tones that resolve to it there.
fn suspended_resolution<'a>(moment: &Moment<'a>, arrival: &KeySegment, key: Key) -> Option<&'a KeySegment> {
    let resolution = moment.segments.get(moment.index + 1)?;
    let is_suspended = arrival.heard.bass_tpc() == key.tonic && !is_root_triad(arrival, key.tonic);
    (is_suspended && resolution.function.key == key && is_root_triad(resolution, key.tonic))
        .then_some(resolution)
}

/// What `cadence.cadential_dominant` finds when neither branch has a candidate: no cadential dominant
/// before the arrival, and no dominant on it.
fn no_candidate(before: Option<&KeySegment>, arrival: &KeySegment) -> Finding {
    let before = before.map_or("no chord heard".into(), describe);
    let found = format!(
        "before the arrival, {before}, no cadential dominant; the arrival, {}, no dominant",
        describe(arrival)
    );
    Finding::new(CADENTIAL_DOMINANT.id, found)
}

/// Returns whether the arrival is the root-position tonic and a fermata ends within what the listener hears
/// ahead of it: the arrival ends a phrase, so the dominant before it is cadential even after a root-position
/// tonic (`cadence.prolonged_tonic`).
fn closes_under_fermata(moment: &Moment, arrival: &KeySegment, key: Key) -> bool {
    let at = arrival.heard.start as usize;
    is_root_triad(arrival, key.tonic) && ends_under_fermata(moment.slices, at, HEARD_AHEAD)
}

/// Returns whether the arrival begins a restatement of earlier music after a dominant triad, which then
/// ends the phrase before rather than resolving into the arrival (`cadence.restated_beginning`).
fn begins_after_triad(moment: &Moment, dominant: &KeySegment, arrival: &KeySegment) -> bool {
    dominant.heard.chord.quality == Quality::Major && begins_restatement(moment, arrival.heard.start as usize)
}
