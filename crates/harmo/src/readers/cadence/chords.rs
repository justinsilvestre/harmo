//! What the cadence rules ask of single chords: whether a segment is a dominant, a tonic, a cadential
//! six-four, and what the melody does over it.

use crate::engine::bass::Bass;
use crate::engine::model::{ChordSegment, KeySegment};
use crate::pitch::Tpc;
use crate::rules::chord::sounding::holds_every_note;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Degree, Key};

/// A major third above a pitch, on the line of fifths.
pub(super) const MAJOR_THIRD: Tpc = 4;
/// A minor seventh above a pitch, on the line of fifths.
pub(super) const MINOR_SEVENTH: Tpc = -2;

/// Returns the key of which the segment is a cadential dominant: a root-position major triad or
/// dominant seventh chord on the key's fifth degree, not heard as an applied chord. Its position is that of the
/// bass on which it settles before the next chord (`settled_bass`).
pub(crate) fn cadential_dominant_key(segment: &KeySegment, slices: &[Slice]) -> Option<Key> {
    let (chord, function) = (segment.heard.chord, segment.function);
    let is_dominant = function.tonicized.is_none()
        && chord.root == dominant(function.key)
        && matches!(chord.quality, Quality::Major | Quality::DominantSeventh)
        && settled_bass(segment, slices) == chord.root;
    is_dominant.then_some(function.key)
}

/// Returns the bass on which a dominant settles before the next chord: the last of its notes to sound in the bass
/// under or without a melody. A minor seventh that the bass passes through after the root leaves the root in place.
/// The bass that the segment is heard over decides where a root in the bass alone doesn't: where the dominant,
/// with its third, first sounds in inversion, so that a later root may only embellish it; and where later bass notes
/// only lie above the root, since the chord may be broken over it or the bass may have risen from it.
pub(crate) fn settled_bass(segment: &KeySegment, slices: &[Slice]) -> Tpc {
    let (chord, heard) = (segment.heard.chord, segment.heard.bass_tpc());
    let is_member = |note: &SliceNote| !note.melody && chord.member_index_enharmonic(note.tpc).is_some();
    let bass = |slice| Slice::bass(slice).filter(|note| is_member(note)).map(|note| (slice, note));
    let line: Vec<(&Slice, &SliceNote)> = slices_in(segment, slices).iter().filter_map(bass).collect();
    let is_root = |(_, note): &(&Slice, &SliceNote)| note.tpc == chord.root;
    let Some(&(_, last)) = line.last() else { return heard };
    let (Some(first_root), Some(root)) = (line.iter().position(is_root), line.iter().rposition(is_root))
    else {
        return last.tpc;
    };
    let (_, below) = line[root];
    let mut after = line[root + 1..].iter().map(|&(_, note)| note);
    let is_stated = |slice: &Slice| slice.notes.iter().any(|note| note.tpc == chord.root + MAJOR_THIRD);
    if after.clone().all(|note| note.tpc == chord.root + MINOR_SEVENTH) {
        let begins_inverted = line[..first_root].iter().any(|&(slice, _)| is_stated(slice));
        if begins_inverted { heard } else { chord.root }
    } else if after.all(|note| note.midi > below.midi) {
        heard
    } else {
        last.tpc
    }
}

/// Returns the segment in the position that its settled bass gives it.
pub(super) fn settled(segment: &KeySegment, slices: &[Slice]) -> KeySegment {
    let bass = Bass { note: Some((0, settled_bass(segment, slices))), ..segment.heard.bass };
    KeySegment { heard: ChordSegment { bass, ..segment.heard }, ..*segment }
}

/// Returns the slices that the segment covers.
pub(super) fn slices_in<'a>(segment: &KeySegment, slices: &'a [Slice]) -> &'a [Slice] {
    let from = &slices[segment.heard.start as usize..];
    let end = from[0].start + segment.heard.duration;
    &from[..from.partition_point(|slice| slice.start < end - 1e-6).max(1)]
}

/// Returns whether the segment is a major or minor triad on `root`, in root position.
pub(crate) fn is_root_triad(segment: &KeySegment, root: Tpc) -> bool {
    let chord = segment.heard.chord;
    chord.root == root
        && matches!(chord.quality, Quality::Major | Quality::Minor)
        && segment.heard.bass_tpc() == root
}

/// Returns whether the segment is the key's tonic triad over its fifth, as a cadential six-four.
pub(crate) fn is_cadential_six_four(segment: &KeySegment, key: Key) -> bool {
    let chord = segment.heard.chord;
    segment.function.key == key
        && chord.root == key.tonic
        && matches!(chord.quality, Quality::Major | Quality::Minor)
        && segment.heard.bass_tpc() == dominant(key)
}

/// How far past an arrival, in quarter notes, the listener hears what it brings: the melody's resolution onto
/// the tonic triad, or the voices that sound with it. It is as far as the listener hears ahead of a moment.
const HEARD_AHEAD: f64 = 2.0;

/// Returns whether the melody closes on the key's tonic over the segment (see `closing_soprano`).
pub fn is_perfect(slices: &[Slice], arrival: &KeySegment, key: Key) -> bool {
    closing_soprano(slices, arrival, key) == Some(key.tonic)
}

/// Returns the melody's pitch over a tonic arrival: the upper voice's first pitch over the segment when it
/// belongs to the tonic triad, or else, as with an appoggiatura or suspension in the melody, the first
/// tonic-triad member that the upper voice reaches within the segment and the resolution window. The upper
/// voice is the highest note sounding, except where the melody voice rests as the segment begins and enters
/// within that window: the notes above it then accompany it, and the melody is read instead. A chord broken upward
/// from its bass alone brings its upper voice at the top of the rise (`top_of_broken_chord`), however soon the reading
/// hears another chord.
pub(super) fn closing_soprano(slices: &[Slice], arrival: &KeySegment, key: Key) -> Option<Tpc> {
    let onset = arrival.heard.start as usize;
    let end = slices[onset].start + arrival.heard.duration.min(HEARD_AHEAD);
    let window = || slices[onset..].iter().take_while(move |s| s.start < end - 1e-6);
    let ahead = slices[onset..].iter().take_while(|s| s.start < slices[onset].start + HEARD_AHEAD - 1e-6);
    if let Some(top) = top_of_broken_chord(ahead, arrival.heard.chord) {
        return Some(top);
    }
    let enters_late = melody(&slices[onset]).is_none() && window().any(|s| melody(s).is_some());
    let voice: fn(&Slice) -> Option<Tpc> = if enters_late { melody } else { soprano };
    let mut line = window().filter_map(voice);
    let first = line.next()?;
    // The tonic triad as it sounds, which in a major key may be minor.
    let is_member = |tpc: &Tpc| match arrival.heard.chord.root == key.tonic {
        true => arrival.heard.chord.member_index_enharmonic(*tpc).is_some_and(|member| member < 3),
        false => [1, 3, 5].iter().any(|&number| *tpc == key.tpc_of(Degree { number, alteration: 0 })),
    };
    if is_member(&first) {
        return Some(first);
    }
    line.find(is_member).or(Some(first))
}

/// Returns the top note of a chord broken upward from its bass: at least three of the chord's notes, struck one at a
/// time from the first slice on, each higher than the one before, and the first of them sounding alone.
fn top_of_broken_chord<'a>(slices: impl Iterator<Item = &'a Slice>, chord: Chord) -> Option<Tpc> {
    let mut rise: Vec<&SliceNote> = Vec::new();
    for slice in slices {
        let mut struck = slice.notes.iter().filter(|note| note.attacked);
        let (Some(note), None) = (struck.next(), struck.next()) else { break };
        let is_alone = !rise.is_empty() || slice.notes.len() == 1;
        let is_higher = rise.last().is_none_or(|last| note.midi > last.midi);
        if !is_alone || !is_higher || chord.member_index_enharmonic(note.tpc).is_none() {
            break;
        }
        rise.push(note);
    }
    (rise.len() >= 3).then(|| rise[rise.len() - 1].tpc)
}

/// Returns the spelling of the highest note of the melody voice sounding in the slice.
fn melody(slice: &Slice) -> Option<Tpc> {
    slice.notes.iter().filter(|note| note.melody).max_by_key(|note| note.midi).map(|note| note.tpc)
}

/// Returns whether the segment sounds as a single voice, at most one note at a time, from its onset for as far
/// as the listener hears ahead. Notes doubled in octaves count as more than one voice.
pub(super) fn is_single_voice(slices: &[Slice], segment: &KeySegment) -> bool {
    let onset = segment.heard.start as usize;
    let end = slices[onset].start + segment.heard.duration.min(HEARD_AHEAD);
    slices[onset..].iter().take_while(|s| s.start < end - 1e-6).all(|s| s.notes.len() <= 1)
}

/// Returns whether the notes state the triad over its root: its root is the lowest note as it opens, and by as far as the
/// listener hears ahead its third sounds in it with no note outside it, as where a suspension has resolved or a chord is
/// broken from its bass.
pub(super) fn is_stated_over_root(slices: &[Slice], segment: &KeySegment) -> bool {
    let chord = segment.heard.chord;
    let sounding = slices_in(segment, slices);
    let end = sounding[0].start + HEARD_AHEAD;
    let is_third = |note: &SliceNote| chord.member_index_enharmonic(note.tpc) == Some(1);
    let states = |slice: &Slice| holds_every_note(&slice.notes, chord) && slice.notes.iter().any(is_third);
    Slice::bass(&sounding[0]).is_some_and(|bass| bass.tpc == chord.root)
        && sounding.iter().take_while(|slice| slice.start < end - 1e-6).any(states)
}

/// Returns whether a chord that follows a dominant triad sounds only as a single voice, so that it begins
/// the next group rather than completing a cadence (`cadence.lone_arrival`).
pub(super) fn begins_alone(slices: &[Slice], dominant: &KeySegment, arrival: &KeySegment) -> bool {
    dominant.heard.chord.quality == Quality::Major && is_single_voice(slices, arrival)
}

/// Returns the spelling of the highest note sounding in the slice.
pub(super) fn soprano(slice: &Slice) -> Option<Tpc> {
    slice.notes.iter().max_by_key(|note| note.midi).map(|note| note.tpc)
}

pub(crate) fn dominant(key: Key) -> Tpc {
    key.tonic + 1
}

pub(crate) fn submediant(key: Key) -> Tpc {
    key.tpc_of(Degree { number: 6, alteration: 0 })
}
