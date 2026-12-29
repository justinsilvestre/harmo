//! The key that a chord leads to: where a key's dominant goes to its tonic, the listener goes back over the chords that led
//! there and names them in that key too, whether or not it was in play when they sounded (docs/design/listener-state.md, "A chord
//! that leads to a dominant").
//!
//! "The continuation makes us reinterpret in retrospect", and the chord to reinterpret is likely "the chord just before the first
//! dominant in the new key" (Aldwell, Schachter and Cadwallader 2019, pp. 248–249); "Back up one chord" from the first that
//! belongs to the new key alone (Kostka, Payne and Almén 2023, p. 304). Where the key was heard already before the chord, the
//! chord only interrupts it: a passage that "continues ... in the key of D and ends with an authentic cadence in that key" was
//! in D all along (p. 256).

use super::chords;
use super::look_back::Ranked;
use super::{key_index, look_back};
use crate::engine::model::{Category, Function};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::function::vocabulary::interpret;
use crate::rules::key::sign::is_dominant_of;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;

/// The dominant and tonic to which a chord leads, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedTo {
    pub key: Key,
    /// The slice at which the dominant begins, or a six-four that delays it.
    pub dominant: usize,
    /// The slice at which the tonic arrives.
    pub tonic: usize,
    pub place: Place,
}

/// Where the chord stands in the music heard first in the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Between two slices heard first in it, or in its dominant: the last before the chord and the first after.
    Between { before: usize, after: usize },
    /// Just before the first such slice.
    JustBefore { after: usize },
}

/// How a key has a chord that leads to its dominant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Has {
    /// It is made of the key's own scale.
    Own,
    /// It is the Neapolitan or an augmented sixth chord.
    Chromatic,
    /// It is borrowed from the parallel minor, and holds its sixth degree or is its tonic triad.
    Borrowed,
    /// It is applied to the dominant.
    OfDominant,
}

impl Has {
    /// Whether the chord may tell of the key where nothing before it was heard in it. A borrowed chord belongs to the parallel key as
    /// much, and an applied chord makes its goal heard and not yet the key around it.
    fn may_open(self) -> bool {
        matches!(self, Has::Own | Has::Chromatic)
    }
}

/// The music heard up to the report point.
pub struct Music<'a, R> {
    pub slices: &'a [Slice],
    /// The note held as the bass at each slice, if any.
    pub basses: &'a [Option<Tpc>],
    /// The readings at a slice as they are ranked before the listener goes back.
    pub rank: R,
}

impl<'a, R: Fn(usize) -> Option<&'a Ranked>> Music<'a, R> {
    /// The names, in the keys that the moment `now` leads to, of the chords heard there, each with the reading it renames.
    pub fn names(&self, now: usize) -> Vec<(Label, Label, LedTo)> {
        let mut found: Vec<(Label, Label, LedTo)> = Vec::new();
        let arrivals = (now + 1..self.slices.len()).take_while(|&at| self.is_same_phrase(at, now));
        let mut arrivals =
            arrivals.flat_map(|at| self.falls_to(at).into_iter().map(move |tonic| (at, tonic))).peekable();
        if arrivals.peek().is_none() {
            return found;
        }
        let Some(ranked) = (self.rank)(now) else { return found };
        for (at, tonic) in arrivals.filter(|&(_, tonic)| ranked.lacks_names_in(tonic)) {
            for key in self.arrives(at, tonic) {
                let Some(led) = self.leads(now, key, at) else { continue };
                let is_open = matches!(led.place, Place::JustBefore { .. });
                for heard in ranked.as_heard() {
                    let has = has(heard.chord(), key).filter(|(has, _)| !is_open || has.may_open());
                    let Some((_, function)) = has else { continue };
                    let name = Label::new(key, function.tonicized, heard.chord(), heard.bass());
                    if !found.iter().any(|(other, _, _)| *other == name) {
                        found.push((name, *heard, led));
                    }
                }
            }
        }
        found
    }

    fn is_same_phrase(&self, at: usize, other: usize) -> bool {
        self.slices[at].phrase == self.slices[other].phrase
    }

    /// The tonics, each a pitch class and a mode, whose triad may sound at the slice with the bass before it a fifth above its
    /// root and the leading tone heard over that bass or another note of the dominant seventh: only there can a dominant in root position go to its tonic. The third that
    /// sounds tells the mode, if one does.
    fn falls_to(&self, at: usize) -> Vec<(u8, Mode)> {
        let is_heard = |at: usize, class: u8| {
            self.slices[at].notes.iter().any(|note| pitch_class(note.tpc) == class % 12)
        };
        let sounds = |class: u8| is_heard(at, class);
        let Some(bass) = self.basses[at - 1] else { return vec![] };
        let tonic = pitch_class(bass - 1);
        let is_in_dominant = |bass: Tpc| [7, 11, 2, 5].contains(&((pitch_class(bass) + 12 - tonic) % 12));
        let mut dominant = (0..at).rev().take_while(|&over| self.basses[over].is_some_and(is_in_dominant));
        if !sounds(tonic) || !dominant.any(|over| is_heard(over, tonic + 11)) {
            return vec![];
        }
        let thirds = [(Mode::Major, sounds(tonic + 4)), (Mode::Minor, sounds(tonic + 3))];
        let is_told = thirds.iter().any(|(_, sounds)| *sounds);
        let modes =
            thirds.into_iter().filter(|(_, sounds)| *sounds || !is_told).map(|(mode, _)| (tonic, mode));
        modes.collect()
    }

    /// The keys on the tonic, in its mode, whose tonic arrives at the slice after its dominant in root position, both heard first in
    /// the key.
    fn arrives(&self, at: usize, (tonic, mode): (u8, Mode)) -> Vec<Key> {
        let Some(here) = (self.rank)(at) else { return vec![] };
        let is_dominant = |label: &Label| {
            label.tonicized.is_none() && label.inversion == 0 && is_dominant_of(label.chord(), label.key)
        };
        let tonics = here.first_labels().filter(|label| is_tonic(label) && label.inversion != 2);
        let mut keys: Vec<Key> = tonics.map(|label| label.key).collect();
        keys.dedup();
        keys.retain(|key| (pitch_class(key.tonic), key.mode) == (tonic, mode));
        if keys.is_empty() {
            return keys;
        }
        let Some(before) = (self.rank)(at - 1) else { return vec![] };
        keys.retain(|key| {
            before.first_labels().any(|label| label.key == *key && is_dominant(label) && is_on_fifth(label))
        });
        keys
    }

    /// How the moment `now` leads to the dominant of `key` that goes to its tonic at `tonic`, if it does: every chord from it on is
    /// heard first in the key, or may lead to its dominant.
    fn leads(&self, now: usize, key: Key, tonic: usize) -> Option<LedTo> {
        let is_dominant = |label: &Label| {
            let is_six_four =
                label.inversion == 2 && label.root == key.tonic && look_back::is_triad(label.quality);
            is_six_four || is_dominant_of(label.chord(), key)
        };
        let back = |from: usize| (0..from).rev().take_while(move |&at| self.is_same_phrase(at, tonic));
        let rank = |at: usize| (self.rank)(at);
        let dominant = back(tonic)
            .take_while(|&at| rank(at).is_some_and(|ranked| ranked.as_heard().any(is_dominant)))
            .last()?;
        if dominant <= now {
            return None;
        }
        let led = |place| Some(LedTo { key, dominant, tonic, place });
        let mut after = dominant;
        let mut chords: Vec<Vec<Chord>> = Vec::new();
        // How many chords lie from the moment's to the next place heard in the key, once the moment is reached.
        let mut count = None;
        for at in back(dominant).filter(|&at| !self.slices[at].notes.is_empty() || at == now) {
            let Some(ranked) = rank(at) else { break };
            if ranked.first_labels().any(|label| label.key == key) {
                if at <= now {
                    return count.and_then(|_| led(Place::Between { before: at, after }));
                }
                (after, chords) = (at, Vec::new());
                continue;
            }
            let mut heard: Vec<Chord> = ranked.as_heard().map(Label::chord).collect();
            heard.retain(|&chord| has(chord, key).is_some());
            heard.sort_unstable_by_key(|chord| (chord.root, chord.quality as u8));
            heard.dedup();
            if heard.is_empty() {
                break;
            }
            if chords.last() != Some(&heard) {
                chords.push(heard);
            }
            if at == now {
                count = Some(chords.len());
            }
        }
        (count == Some(1)).then(|| led(Place::JustBefore { after })).flatten()
    }
}

/// Whether the root is the key's fifth degree, as that of a dominant that is no leading-tone chord is.
fn is_on_fifth(label: &Label) -> bool {
    pitch_class(label.root) == pitch_class(label.key.tonic + 1)
}

fn is_tonic(label: &Label) -> bool {
    let quality = if label.key.mode == Mode::Major { Quality::Major } else { Quality::Minor };
    label.tonicized.is_none() && label.root == label.key.tonic && label.quality == quality
}

/// How the key has the chord, as one that may lead to its dominant, with its function there: a chord of its own, the Neapolitan or
/// an augmented sixth chord, a chord borrowed from the parallel minor, or one applied to the dominant. Of the borrowed chords,
/// those with the lowered seventh degree are "least common" (Kostka, Payne and Almén 2023, pp. 362–363), and a chord applied to
/// another degree points to that one.
fn has(chord: Chord, key: Key) -> Option<(Has, Function)> {
    let is_own = chords::belongs(chord, key_index(pitch_class(key.tonic), key.mode));
    let lowered_sixth = key.tonic - 4;
    let how = |function: &Function| match function.category {
        Category::Diatonic => is_own.then_some(Has::Own),
        Category::Chromatic => (chord.quality != Quality::Augmented).then_some(Has::Chromatic),
        Category::Mixture if key.mode == Mode::Minor => None,
        Category::Mixture => {
            let is_minor_tonic = chord.root == key.tonic && chord.quality == Quality::Minor;
            (is_minor_tonic || chord.members().any(|note| note == lowered_sixth)).then_some(Has::Borrowed)
        }
        Category::Applied => {
            function.tonicized.is_some_and(|goal| goal.tonic == key.tonic + 1).then_some(Has::OfDominant)
        }
    };
    interpret(key, chord).into_iter().find_map(|function| Some((how(&function)?, function)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::{C, beats, reading};
    use crate::offers::order::look_back::testing::first_of;
    use crate::pitch::tpc_from_name;

    const A: (&str, Mode) = ("A", Mode::Minor);
    const E: (&str, Mode) = ("E", Mode::Minor);
    const E_MAJOR: (&str, Mode) = ("E", Mode::Major);

    fn notes(label: &Label) -> Vec<&'static str> {
        const NAMES: [&str; 12] = ["F", "C", "G", "D", "A", "E", "B", "F#", "C#", "G#", "D#", "Bb"];
        let name =
            |note: Tpc| *NAMES.iter().find(|name| tpc_from_name(name) == Some(note)).expect("a note named");
        label.chord().members().map(name).collect()
    }

    /// The names that the chords of the slice `now` are given, where each slice has the readings given, the first ranked first and
    /// each in root position.
    fn names(readings: &[Vec<Label>], now: usize) -> Vec<(String, Place)> {
        let sounding: Vec<Vec<&str>> = readings.iter().map(|labels| notes(&labels[0])).collect();
        let slices = beats(&sounding.iter().map(Vec::as_slice).collect::<Vec<_>>());
        let basses: Vec<Option<Tpc>> = readings.iter().map(|labels| Some(labels[0].bass())).collect();
        let ranked: Vec<Ranked> = readings.iter().map(|labels| first_of(labels)).collect();
        let music = Music { slices: &slices, basses: &basses, rank: |at: usize| ranked.get(at) };
        let told = |(name, _, led): (Label, Label, LedTo)| {
            (format!("{} in {}", name.figure(), name.key.name()), led.place)
        };
        music.names(now).into_iter().map(told).collect()
    }

    fn close_in_e() -> [Vec<Label>; 2] {
        [
            vec![reading(E, None, ("B", Quality::DominantSeventh))],
            vec![reading(E, None, ("E", Quality::Minor))],
        ]
    }

    fn after(first: Label, chords: &[Label], close: [Vec<Label>; 2]) -> Vec<Vec<Label>> {
        let chords = chords.iter().map(|label| vec![*label]);
        std::iter::once(vec![first]).chain(chords).chain(close).collect()
    }

    fn f_major() -> Label {
        reading(A, None, ("F", Quality::Major))
    }

    #[test]
    fn a_neapolitan_between_two_chords_heard_in_a_key_is_named_in_it() {
        let music = after(reading(E, None, ("E", Quality::Minor)), &[f_major()], close_in_e());
        assert_eq!(names(&music, 1), [("bII in e".to_string(), Place::Between { before: 0, after: 2 })]);
    }

    #[test]
    fn a_neapolitan_just_before_a_keys_first_dominant_is_named_in_it() {
        let music = after(reading(C, None, ("C", Quality::Major)), &[f_major()], close_in_e());
        assert_eq!(names(&music, 1), [("bII in e".to_string(), Place::JustBefore { after: 2 })]);
    }

    #[test]
    fn two_chords_before_a_dominant_nothing_is_named_in_a_key_not_heard_before() {
        let g_minor = reading(("G", Mode::Minor), None, ("G", Quality::Minor));
        let music = after(g_minor, &[f_major(), reading(C, None, ("C", Quality::Major))], close_in_e());
        assert_eq!(names(&music, 1), []);
    }

    #[test]
    fn a_borrowed_chord_is_named_only_in_a_key_heard_before_it() {
        let close =
            [("B", Quality::DominantSeventh), ("E", Quality::Major)].map(|c| vec![reading(E_MAJOR, None, c)]);
        let a_minor = reading(A, None, ("A", Quality::Minor));
        let heard = after(reading(E_MAJOR, None, ("E", Quality::Major)), &[a_minor], close.clone());
        assert_eq!(names(&heard, 1), [("iv in E".to_string(), Place::Between { before: 0, after: 2 })]);
        assert_eq!(names(&after(reading(C, None, ("C", Quality::Major)), &[a_minor], close), 1), []);
    }

    #[test]
    fn a_chord_that_the_key_cannot_name_ends_the_way_back() {
        let e_flat = reading(("Bb", Mode::Major), None, ("Bb", Quality::Major));
        let music = after(reading(E, None, ("E", Quality::Minor)), &[f_major(), e_flat], close_in_e());
        assert_eq!(names(&music, 1), []);
    }
}
