//! How a chord segment grows slice by slice: its duration, the chord members it has heard,
//! and the bass that the bass rules decide.

use crate::engine::bass::{Bass, BassNote};
use crate::engine::model::{ChordSegment, HeldBass};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::memory::bass::BassMemory;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;

/// Returns the segment that a chord opens on the moment's slice.
pub fn open_segment(chord: Chord, moment: &Moment, rules: &RuleSet) -> ChordSegment {
    let start = moment.index as u32;
    let empty = ChordSegment {
        chord,
        start,
        duration: 0.0,
        members_heard: 0,
        bass: Bass::default(),
        held_bass: None,
        listening: Default::default(),
    };
    extend_segment(empty, moment.slice(), &moment.bass_memory(), rules)
}

/// Returns the lowest note of the moment's slice if it sounded on, held or struck again,
/// as the lowest note of the slice before, under the previous segment of another chord.
pub fn held_bass_after(previous: &ChordSegment, chord: Chord, moment: &Moment) -> Option<HeldBass> {
    held_bass(previous, chord, moment, |midi| midi)
}

/// Returns the lowest note of the moment's slice as `held_bass_after` does, but where it has the pitch class of
/// the lowest note of the slice before in any octave: a pedal point "may be struck again" (Kostka, Payne and
/// Almén 2023, pp. 210–211), and is followed through octave restrikes of its pitch class. Used by the search
/// that holds a listener state. A note that the chord before has as a member begins as a chord tone however it
/// was held under the chords before that one: a pedal "ends up as a chord tone when the harmony is once more in
/// agreement with it" (p. 210), and held on from there it begins again.
pub fn held_bass_by_pitch_class(previous: &ChordSegment, chord: Chord, moment: &Moment) -> Option<HeldBass> {
    (previous.chord != chord).then(|| held_bass_into_another_chord(previous, moment)).flatten()
}

/// Returns what `held_bass_by_pitch_class` returns for any chord but the previous segment's: the chord that follows
/// matters only in being another.
pub fn held_bass_into_another_chord(previous: &ChordSegment, moment: &Moment) -> Option<HeldBass> {
    let held = held_bass_on(previous, moment, |midi| midi.rem_euclid(12))?;
    let is_member = previous.chord.member_index_enharmonic(held.tpc).is_some();
    Some(HeldBass { began_as_chord_tone: held.began_as_chord_tone || is_member, ..held })
}

fn held_bass(
    previous: &ChordSegment,
    chord: Chord,
    moment: &Moment,
    sound: impl Fn(i32) -> i32,
) -> Option<HeldBass> {
    (previous.chord != chord).then(|| held_bass_on(previous, moment, sound)).flatten()
}

/// Returns the bass held from the previous segment into one of another chord.
fn held_bass_on(previous: &ChordSegment, moment: &Moment, sound: impl Fn(i32) -> i32) -> Option<HeldBass> {
    let before = moment.slices.get(moment.index.checked_sub(1)?)?.bass()?;
    let now = moment.slice().bass()?;
    if sound(before.midi) != sound(now.midi) {
        return None;
    }
    let began_as_chord_tone = match previous.held_bass {
        Some(held) if sound(held.midi) == sound(now.midi) => held.began_as_chord_tone,
        _ => previous.chord.member_index_enharmonic(now.tpc).is_some(),
    };
    Some(HeldBass { midi: now.midi, tpc: now.tpc, began_as_chord_tone })
}

/// Returns a segment extended by one more slice, given the bass the listener holds there.
/// Where the segment follows an answer among the members that may be the bass, the rules hear on from the bass
/// they decided, and the segment keeps its answer.
pub fn extend_segment(
    mut segment: ChordSegment,
    slice: &Slice,
    memory: &BassMemory,
    rules: &RuleSet,
) -> ChordSegment {
    if !segment.bass.follows_answer {
        return hear_slice(segment, slice, memory, rules);
    }
    let answer = segment.bass.note;
    segment.bass.note = segment.bass.decided;
    let mut segment = hear_slice(segment, slice, memory, rules);
    (segment.bass.decided, segment.bass.note) = (segment.bass.note, answer);
    segment
}

fn hear_slice(
    mut segment: ChordSegment,
    slice: &Slice,
    memory: &BassMemory,
    rules: &RuleSet,
) -> ChordSegment {
    let remembered = memory.remembered.is_some();
    let lowest = slice.bass().map(|n| n.midi);
    let bass_part = slice.notes.iter().map(|n| n.part).max();
    let opens_segment = segment.duration == 0.0;
    segment.duration += slice.duration;
    for note in &slice.notes {
        let Some(member) = segment.chord.member_index(note.tpc) else {
            continue;
        };
        segment.members_heard |= 1 << member;
        let (midi, tpc, metric_level) = (note.midi, note.tpc, slice.metric_level);
        let is_slice_bass = lowest == Some(midi);
        let is_bass_part = bass_part == Some(note.part);
        let attacked = note.attacked;
        let heard = BassNote {
            midi,
            tpc,
            member,
            is_slice_bass,
            attacked,
            is_bass_part,
            metric_level,
            opens_segment,
        };
        segment.bass = rules.chord.hear_bass(segment.bass, &heard).hear_possible(&heard, remembered);
    }
    segment
}
