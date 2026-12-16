//! Whether a reading offered ends a phrase at a moment, by conditions alone, in the search that holds a listener
//! state (docs/design/listener-state.md, "Phrase endings"). Nothing here weighs or compares.
//!
//! A phrase ending is in play at a cadence or at a gap, and is settled when the next group is heard to begin
//! (`rules::key::group_boundary::begins_group`). Whether a group so ended is a phrase or a subphrase is open, since
//! "what sounds like a phrase to one listener might be a subphrase to another listener" (Kostka, Payne and Almén
//! 2023, p. 151), and so is whether a phrase must end with a cadence (Caplin 2024, p. 17, note 27): every ending in
//! play that the notes do not contradict is offered.
//!
//! - **At a cadence:** "the cadence would usually be the final event in the group" (Caplin 2024, p. 16), and "a
//!   significant grouping discontinuity must be manifest for us not to hear a PAC" (p. 211). So a cadence ends a
//!   phrase where it arrives, unless a new group begins on its arrival, which groups forward instead (p. 169).
//!   Where no gap follows, whether it ends a phrase or only a subphrase, or extends the phrase (Kostka, Payne and
//!   Almén 2023, pp. 147, 151), stays open.
//! - **The half cadence on the dominant of an authentic cadence:** a half cadence "must be experienced as the
//!   final event of a larger group", and "the subsequent event is heard to initiate a new group" (Caplin 2024,
//!   p. 102). So the dominant ends a phrase as a half cadence only where a new group begins on the tonic after it.
//! - **At a gap:** the last onset before a new group begins ends the group (Temperley 2001, p. 68), and the last
//!   onset of the piece ends a phrase (p. 71). Where that onset falls within the final harmony of a cadence ending
//!   there, the ending is the cadence's: the arrival is "where the final harmony of the cadential progression first
//!   appears", and the melody often closes "somewhat after" it (Caplin 2024, p. 31).

use crate::engine::model::KeyHypothesisId;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::readers::cadence::Cadence;
use crate::readers::cadence::judgment::Judgment;
use crate::readers::cadence::reader::{judgments_heard, judgments_top};
use crate::rules::key::group_boundary::begins_group;
use crate::score::slicing::Slice;

/// How far past an onset `begins_group` hears, in quarter notes.
const LOOK_AHEAD: f64 = 2.0;
const EPSILON: f64 = 1e-6;

/// A cadence that a reading hears, as the phrase endings read it.
#[derive(Clone, Copy, Debug)]
pub struct HeardCadence {
    pub cadence: Cadence,
    /// For a half cadence heard in place of an authentic cadence, the slice of that cadence's tonic, on which a new
    /// group must begin.
    pub tonic: Option<usize>,
}

/// The cadence of a judgment and the half cadence it may be heard to make in its place, each as the phrase endings
/// read it.
pub fn heard_cadences(judgment: &Judgment) -> impl Iterator<Item = HeardCadence> + '_ {
    let cadence = judgment.cadence();
    let alternatives = judgment
        .alternatives
        .iter()
        .map(move |alternative| HeardCadence { cadence: alternative.cadence(), tonic: Some(cadence.slice) });
    std::iter::once(HeardCadence { cadence, tonic: None }).chain(alternatives)
}

/// Returns whether the reading of `hypothesis` ends a phrase at the moment heard, from its cadences judged on
/// `lag` quarter notes after their arrival.
pub fn hears_phrase_end(heard: &Heard, hypothesis: KeyHypothesisId, lag: f64) -> bool {
    let slices = heard.slices();
    let is_judged = |judgment: &&Judgment| {
        heard.is_over() || heard.end() > slices[judgment.cadence().slice].start + lag + EPSILON
    };
    let judgments = judgments_heard(heard, hypothesis, lag);
    let cadences: Vec<HeardCadence> = judgments.iter().filter(is_judged).flat_map(heard_cadences).collect();
    ends_phrase_now(heard, hypothesis, &cadences)
}

/// Returns the slices at which the reading held after each moment ends a phrase, each moment heard as given:
/// "the reading held" is the first in the order the listener states keep, which names no preference.
pub fn ending_slices_now<'a>(moments: impl Iterator<Item = Heard<'a>>, lag: f64) -> Vec<usize> {
    let ends = |heard: &Heard| heard.held_after(heard.now()).is_some_and(|h| hears_phrase_end(heard, h, lag));
    moments.filter(|heard| ends(heard)).map(|heard| heard.now()).collect()
}

/// Returns the slices at which the reading ranked first at the end ends a phrase, with the whole piece heard: the
/// first reading in the order the listener states keep, which names no preference.
pub fn ending_slices_top(analysis: &Analysis, slices: &[Slice], lag: f64) -> Vec<usize> {
    let Some(&(hypothesis, _)) = analysis.settled.first() else { return vec![] };
    let judgments = judgments_top(analysis, slices, lag);
    let cadences: Vec<HeardCadence> = judgments.iter().flat_map(heard_cadences).collect();
    let last = slices.len().saturating_sub(1);
    let ends =
        |&now: &usize| ends_phrase_now(&Heard::through(analysis, slices, now, last), hypothesis, &cadences);
    (0..slices.len()).filter(ends).collect()
}

/// Returns whether the reading of `hypothesis`, whose cadences heard are `cadences`, ends a phrase at the moment.
pub fn ends_phrase_now(heard: &Heard, hypothesis: KeyHypothesisId, cadences: &[HeardCadence]) -> bool {
    let now = heard.now();
    let endings: Vec<usize> =
        cadences.iter().filter(|c| ends_at_cadence(heard, c)).map(|c| c.cadence.slice).collect();
    if endings.contains(&now) {
        return true;
    }
    let chord_start = heard.segment_covering(hypothesis, now).map_or(now, |segment| segment.slices.0);
    let is_cadences = endings.iter().any(|&arrival| chord_start <= arrival && arrival < now);
    ends_group(heard, now) && !is_cadences
}

/// Reports whether a cadence heard ends a phrase where it arrives.
pub fn ends_at_cadence(heard: &Heard, heard_cadence: &HeardCadence) -> bool {
    match heard_cadence.tonic {
        Some(tonic) => group_heard_to_begin(heard, tonic),
        None => !group_heard_to_begin(heard, heard_cadence.cadence.slice),
    }
}

/// Reports whether `at` is the last onset before a new group is heard to begin, or the last onset of the piece.
fn ends_group(heard: &Heard, at: usize) -> bool {
    let slices = heard.slices();
    if !has_onset(heard, at) {
        return false;
    }
    match (at + 1..slices.len()).find(|&next| has_onset(heard, next)) {
        Some(next) => group_heard_to_begin(heard, next),
        None => heard.is_over(),
    }
}

/// Reports whether a new group begins at `at`, once the music heard reaches as far past it as that is judged.
fn group_heard_to_begin(heard: &Heard, at: usize) -> bool {
    let slices = heard.slices();
    let is_judged =
        heard.is_over() || slices.get(at).is_some_and(|s| s.start + LOOK_AHEAD <= heard.end() + EPSILON);
    is_judged && (begins_group(slices, at) || begins_group_in_melody(heard, at))
}

/// Reports whether a new group begins at `at` in the melody alone, the accompaniment going on: a melody note begins
/// there after a gap in the melody larger than the gap before it and the gap after this note, heard as far as the
/// look-ahead. "A phrase ending is marked only by a gap in one voice (normally the melody), while the
/// accompaniment continues" (Temperley 2001, p. 75); the gap is measured as `begins_group` measures it (p. 67).
fn begins_group_in_melody(heard: &Heard, at: usize) -> bool {
    let start = heard.slices()[at].start;
    let count = heard.melody_count();
    let onset_at = |i: usize| heard.melody_note(i).map_or(f64::INFINITY, |note| note.onset);
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = (low + high) / 2;
        if onset_at(middle) < start - EPSILON { low = middle + 1 } else { high = middle }
    }
    let index = low;
    if index < 2 || index >= count || (onset_at(index) - start).abs() > EPSILON {
        return false;
    }
    let gap_after = |i: usize, next: f64| {
        let note = heard.melody_note(i).expect("begun");
        (next - note.onset) + (next - (note.onset + note.duration).min(next))
    };
    let heard_until = start + LOOK_AHEAD;
    let next = onset_at(index + 1).min(heard_until);
    let gap = gap_after(index - 1, start);
    gap > gap_after(index - 2, onset_at(index - 1)) + EPSILON && gap > gap_after(index, next) + EPSILON
}

fn has_onset(heard: &Heard, at: usize) -> bool {
    heard.slices().get(at).is_some_and(|slice| slice.notes.iter().any(|note| note.attacked))
}
