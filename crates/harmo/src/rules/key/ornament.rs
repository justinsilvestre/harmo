//! Tells a note foreign to a key that decorates a chord of the key from one that belongs to a chord of another.
//!
//! A neighboring tone "is used to embellish a single tone, which is heard both before and after the neighbor", and "may be
//! diatonic or chromatic"; a chromatic lower neighbor "acts as a leading tone to the tone it ornaments" (Kostka, Payne and
//! Almén 2023, p. 195). So a leading tone that returns to the tone it left, while the chord goes on, is "nonessential
//! chromaticism" and points to no key, against a note that "belong[s] to an F♯ major triad" (pp. 255–256).
//! That the chord goes on is told by the notes around it, from the note before it until its line has returned: one chord
//! of the key holds them all. This test is our inference from those pages.

use crate::engine::listened::examined;
use crate::pitch::Tpc;
use crate::rules::chord::nonchord_tone::{Motion, NoteLine};
use crate::score::lines::onset_index;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, QUALITIES};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;

/// The notes that sound from the note before a neighboring tone in its line until the line has returned to that note.
pub struct Surroundings {
    tones: Vec<Tone>,
}

/// A note spelled `tpc`, and whether it is a neighboring tone itself.
#[derive(PartialEq)]
struct Tone {
    tpc: Tpc,
    returns: bool,
}

impl Surroundings {
    /// Returns what sounds around a note of slice `at`, or `None` where its line doesn't return to the note it came from.
    pub fn of(slices: &[Slice], (at, note): (usize, &SliceNote)) -> Option<Surroundings> {
        let returned = returns_at(slices, (at, note))?;
        let from = onset_index(slices, at, note).saturating_sub(1);
        let mut tones = Vec::new();
        for (slice, sounding) in (from..=returned).flat_map(|s| slices[s].notes.iter().map(move |n| (s, n))) {
            let returns = returns_at(slices, (slice, sounding)).is_some();
            let tone = Tone { tpc: sounding.tpc, returns };
            if !tones.contains(&tone) {
                tones.push(tone);
            }
        }
        Some(Surroundings { tones })
    }

    /// Reports whether one chord of the key goes on around the note: a diatonic chord holds every other note, its root and
    /// third among them, leaving out the neighboring tones foreign to the key.
    pub fn hold_chord_of(&self, key: Key) -> bool {
        belong_to_chord_of(key, &self.others(key))
    }

    /// Reports whether the chord holds all that `hold_chord_of` asks of the key's own chord. The note then adds to that
    /// chord, as a seventh added to a triad does, and is a chord tone.
    pub fn belong_to(&self, chord: Chord, key: Key) -> bool {
        self.others(key).iter().all(|&tpc| chord.member_index(tpc).is_some())
    }

    /// Reports whether some diatonic chord of `new` holds the note `tpc` with all that `hold_chord_of` asks of the chord of
    /// `key`.
    pub fn belong_with(&self, tpc: Tpc, new: Key, key: Key) -> bool {
        let mut tones = self.others(key);
        tones.push(tpc);
        belong_to_chord_of(new, &tones)
    }

    fn others(&self, key: Key) -> Vec<Tpc> {
        let others = self.tones.iter().filter(|tone| !tone.returns || key.is_scale_tone(tone.tpc));
        others.map(|tone| tone.tpc).collect()
    }
}

/// Reports whether a note foreign to the key decorates a chord of the key that goes on around it.
pub fn decorates_chord_of(key: Key, slices: &[Slice], at: (usize, &SliceNote)) -> bool {
    chord_may_go_on(key, slices, at)
        && Surroundings::of(slices, at).is_some_and(|around| around.hold_chord_of(key))
}

/// Reports whether the notes heard so far leave open that a chord of the key goes on around a note, so that the music after
/// the note need be examined: one diatonic chord holds those of the key's scale, from just before the note.
pub fn chord_may_go_on(key: Key, slices: &[Slice], (at, note): (usize, &SliceNote)) -> bool {
    let from = onset_index(slices, at, note).saturating_sub(1);
    let heard = || slices[from..=at].iter().flat_map(|slice| &slice.notes).map(|note| note.tpc);
    let holds = |chord: Chord| {
        let is_member = |tpc| !key.is_scale_tone(tpc) || chord.member_index(tpc).is_some();
        is_diatonic(chord, key) && heard().all(is_member)
    };
    chords_on(heard()).any(holds)
}

/// Returns the slice at which a note's line returns to the note it came to it from by step, if it does. The music after the
/// note is examined only where the line came by step.
fn returns_at(slices: &[Slice], (at, note): (usize, &SliceNote)) -> Option<usize> {
    let line_so_far = NoteLine::heard_until(slices, at, note, slices[at].start);
    if !matches!(line_so_far.approach(), Motion::Step(_)) {
        return None;
    }
    let (line, left) = NoteLine::until_it_moves(slices, at, note);
    examined(left);
    line.returns_by_step().then_some(left)
}

/// Reports whether one diatonic chord of the key holds all the tones, its root and third among them.
fn belong_to_chord_of(key: Key, tones: &[Tpc]) -> bool {
    let holds = |chord: Chord| {
        chord.members().take(2).all(|member| tones.contains(&member))
            && tones.iter().all(|&tpc| chord.member_index(tpc).is_some())
            && is_diatonic(chord, key)
    };
    chords_on(tones.iter().copied()).any(holds)
}

fn chords_on(roots: impl Iterator<Item = Tpc>) -> impl Iterator<Item = Chord> {
    roots.flat_map(|root| QUALITIES.iter().map(move |&quality| Chord::new(root, quality)))
}
