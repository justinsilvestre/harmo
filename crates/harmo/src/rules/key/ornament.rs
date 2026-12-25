//! Tells a note foreign to a key that decorates a chord of the key from one that belongs to a chord of another.
//!
//! A neighboring tone "is used to embellish a single tone, which is heard both before and after the neighbor", and "may be
//! diatonic or chromatic"; a chromatic lower neighbor "acts as a leading tone to the tone it ornaments" (Kostka, Payne and
//! Almén 2023, p. 195). So a leading tone that returns to the tone it left, while the chord goes on, is "nonessential
//! chromaticism" and points to no key, against a note that "belong[s] to an F♯ major triad" (pp. 255–256).
//! That the chord goes on is told by the notes around it, from the note before it until its line has moved on: one chord
//! of the key holds them all. This test is our inference from those pages.

use crate::engine::listened::examined;
use crate::pitch::Tpc;
use crate::rules::chord::nonchord_tone::{Motion, NoteLine};
use crate::score::lines::onset_index;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, QUALITIES};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};
use std::sync::LazyLock;

/// Which notes count as ornaments by their lines.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Figure {
    /// Neighboring tones alone.
    Neighbor,
    /// Also incomplete neighbors, approached by leap and left by step: "appoggiaturas (also called incomplete neighbors)"
    /// (Kostka, Payne and Almén 2023, pp. 205–206), or, as we infer, from silence.
    NeighborOrLeaning,
}

/// The notes that sound around an ornament, from the note before it in its line until the line has moved on from it, but for
/// the other ornaments foreign to the key it is heard in.
pub struct Surroundings {
    tones: Vec<Tpc>,
}

impl Surroundings {
    /// Returns what sounds around a note of slice `at` foreign to the key, where a chord of the key goes on around it, or `None`
    /// where none does or the note's line doesn't make it such a figure.
    /// One diatonic chord then holds all the tones, its root and third among them.
    pub fn in_chord_of(
        key: Key,
        slices: &[Slice],
        (at, note): (usize, &SliceNote),
        figure: Figure,
    ) -> Option<Surroundings> {
        if !chord_may_go_on(key, slices, (at, note)) {
            return None;
        }
        let resolved = resolves_at(slices, (at, note), figure)?;
        let from = onset_index(slices, at, note).saturating_sub(1);
        let sounding = (from..=resolved).flat_map(|s| slices[s].notes.iter().map(move |n| (s, n)));
        let is_ornament = |at: (usize, &SliceNote)| {
            !key.is_scale_tone(at.1.tpc) && resolves_at(slices, at, figure).is_some()
        };
        let mut tones: Vec<Tpc> = Vec::new();
        for (slice, note) in sounding {
            if !tones.contains(&note.tpc) && !is_ornament((slice, note)) {
                tones.push(note.tpc);
            }
        }
        belong_to_chord_of(key, &tones).then_some(Surroundings { tones })
    }

    /// Reports whether the chord also holds all of them. The note then adds to that chord, as a seventh added to a triad does,
    /// and is a chord tone.
    pub fn belong_to(&self, chord: Chord) -> bool {
        self.tones.iter().all(|&tpc| chord.member_index(tpc).is_some())
    }

    /// Reports whether some diatonic chord of another key holds them all with the note `tpc`.
    pub fn belong_with(&self, tpc: Tpc, other: Key) -> bool {
        belong_to_chord_of(other, &[&self.tones[..], &[tpc]].concat())
    }
}

/// Reports whether a note is a neighboring tone, its line returning to the note it came from.
pub fn is_neighbor(slices: &[Slice], at: (usize, &SliceNote)) -> bool {
    resolves_at(slices, at, Figure::Neighbor).is_some()
}

/// Reports whether a neighboring tone foreign to the key decorates a chord of the key that goes on around it.
pub fn decorates_chord_of(key: Key, slices: &[Slice], at: (usize, &SliceNote)) -> bool {
    Surroundings::in_chord_of(key, slices, at, Figure::Neighbor).is_some()
}

/// Reports whether the notes heard so far leave open that a chord of the key goes on around a note, so that the music after
/// the note need be examined: one diatonic chord holds those of the key's scale, from just before the note.
fn chord_may_go_on(key: Key, slices: &[Slice], (at, note): (usize, &SliceNote)) -> bool {
    let from = onset_index(slices, at, note).saturating_sub(1);
    let heard = slices[from..=at].iter().flat_map(|slice| &slice.notes).map(|note| note.tpc);
    let (of_scale, others): (Vec<Tpc>, Vec<Tpc>) = heard.partition(|&tpc| key.is_scale_tone(tpc));
    let (of_scale, others) = (tones_from(key, &of_scale), tones_from(key, &others));
    chords_of(key.mode)
        .iter()
        .any(|chord| chord.root & (of_scale | others) != 0 && of_scale & !chord.all == 0)
}

/// Returns the slice at which a note's line moves on from it, if that makes it the figure. The music after the note is examined
/// only where the way the line came to it allows that.
fn resolves_at(slices: &[Slice], (at, note): (usize, &SliceNote), figure: Figure) -> Option<usize> {
    let approach = NoteLine::heard_until(slices, at, note, slices[at].start).approach();
    let may_lean = figure == Figure::NeighborOrLeaning
        && matches!(approach, Motion::Leap(_) | Motion::Silence)
        && onset_index(slices, at, note) > 0;
    if !may_lean && !matches!(approach, Motion::Step(_)) {
        return None;
    }
    let (line, left) = NoteLine::until_it_moves(slices, at, note);
    examined(left);
    (line.returns_by_step() || may_lean && matches!(line.departure(), Motion::Step(_))).then_some(left)
}

/// Reports whether one diatonic chord of the key holds all the tones, its root and third among them.
fn belong_to_chord_of(key: Key, tones: &[Tpc]) -> bool {
    let tones = tones_from(key, tones);
    chords_of(key.mode).iter().any(|chord| chord.root_and_third & !tones == 0 && tones & !chord.all == 0)
}

/// A set of spelled notes, bit `i + MIDDLE` standing for the note `i` fifths above a key's tonic. The signs of a key are
/// asked for at every slice, so that these tests take a large share of the time.
type Tones = u128;
const MIDDLE: i32 = 64;

fn tones_from(key: Key, tones: &[Tpc]) -> Tones {
    tones.iter().fold(0, |set, tpc| set | 1 << (tpc - key.tonic + MIDDLE))
}

/// A diatonic chord of a key, by the notes from its tonic.
struct ChordTones {
    root: Tones,
    root_and_third: Tones,
    all: Tones,
}

/// Returns the diatonic chords of a key in the mode.
fn chords_of(mode: Mode) -> &'static [ChordTones] {
    static CHORDS: LazyLock<[Vec<ChordTones>; 2]> =
        LazyLock::new(|| [Mode::Major, Mode::Minor].map(find_chords));
    &CHORDS[usize::from(mode == Mode::Minor)]
}

fn find_chords(mode: Mode) -> Vec<ChordTones> {
    let key = Key::new(0, mode);
    let roots = (-MIDDLE / 2..MIDDLE / 2).filter(|&tpc| key.is_scale_tone(tpc));
    let chords = roots.flat_map(|root| QUALITIES.iter().map(move |&quality| Chord::new(root, quality)));
    let tones = |chord: Chord| {
        let members: Vec<Tpc> = chord.members().collect();
        let of_first = |count: usize| tones_from(key, &members[..count]);
        ChordTones { root: of_first(1), root_and_third: of_first(2), all: tones_from(key, &members) }
    };
    chords.filter(|&chord| is_diatonic(chord, key)).map(tones).collect()
}
