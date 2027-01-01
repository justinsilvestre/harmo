//! The key that a chord leads to: where a key's dominant goes to its tonic, the listener goes back over the chords that led
//! there and names them in that key too, whether or not it was in play when they sounded (docs/design/listener-state.md, "A chord
//! that leads to a dominant").
//!
//! "The continuation makes us reinterpret in retrospect", and the chord to reinterpret is likely "the chord just before the first
//! dominant in the new key" (Aldwell, Schachter and Cadwallader 2019, pp. 248–249); "Back up one chord" from the first that
//! belongs to the new key alone (Kostka, Payne and Almén 2023, p. 304). Where the key was heard already before the chord, the
//! chord only interrupts it: a passage that "continues ... in the key of D and ends with an authentic cadence in that key" was
//! in D all along (p. 256).
//!
//! The dominant needn't go to its tonic for that. At the opening of the "Waldstein" Sonata it is at "the arrival of the V" that the
//! chord before is heard anew (Lerdahl 2001, p. 203). The listener is sure of the dominant where a six-four has announced it, which
//! "stands for the V that it is delaying" (Kostka, Payne and Almén 2023, p. 286), and where the music comes to rest on it, as in a half
//! cadence, known once "the subsequent event is heard to initiate a new group" (Caplin 2024, p. 102).

use super::chords;
use super::look_back::Ranked;
use super::{KEYS, key_index, look_back};
use crate::engine::model::{Category, Function};
use crate::offers::beat::BEAT_LEVEL;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::function::vocabulary::interpret;
use crate::rules::key::sign::is_dominant_of;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
use std::sync::OnceLock;

/// How many fifths at most a key's tonic lies from the root of a chord it has, with room to spare.
pub(super) const REACH: Tpc = 14;

/// The dominant to which a chord leads, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedTo {
    pub key: Key,
    /// The slice at which the dominant begins, or a six-four that delays it.
    pub dominant: usize,
    /// The slice at which the dominant itself begins, after any such six-four.
    pub struck: usize,
    pub shown: Shown,
    pub place: Place,
}

/// What shows the listener that the chord is the dominant of the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// It goes to its tonic at the slice.
    Tonic(usize),
    /// It goes to the triad on the sixth degree at the slice, in place of the tonic.
    Submediant(usize),
    /// The six-four before it goes to it at the slice.
    SixFour(usize),
    /// The music comes to rest on it, up to the slice, the last at which it sounds before a new group begins or the music ends.
    Rest(usize),
    /// It fills the measure that ends with the slice.
    Measure(usize),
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

/// The music heard up to the report point.
pub struct Music<'a, R, K> {
    pub slices: &'a [Slice],
    /// The note held as the bass at each slice, if any.
    pub basses: &'a [Option<Tpc>],
    /// Whether a new group is heard to begin at each slice.
    pub begins_group: &'a [bool],
    /// Whether the music has ended.
    pub is_over: bool,
    /// The readings at a slice as they are ranked before the listener goes back.
    pub rank: R,
    /// Those readings, where they have been ranked already: `None` where they haven't.
    pub known: K,
}

impl<'a, R, K> Music<'a, R, K>
where
    R: Fn(usize) -> Option<&'a Ranked>,
    K: Fn(usize) -> Option<Option<&'a Ranked>>,
{
    /// The names, in the keys that the moment `now` leads to, of the chords heard there, each with the reading it renames. Only those
    /// that `is_wanted` are looked for.
    pub fn names(&self, now: usize, is_wanted: &impl Fn(&Label) -> bool) -> Vec<(Label, Label, LedTo)> {
        let mut found: Vec<(Label, Label, LedTo)> = Vec::new();
        let mut wanted: Vec<((u8, Mode), bool)> = Vec::new();
        let wants_name_in = |ranked: &Ranked, tonic| match wanted.iter().find(|(other, _)| *other == tonic) {
            Some(&(_, is_open)) => is_open,
            None => {
                let is_open =
                    ranked.lacks_names_in(tonic) && names_in(tonic, ranked).any(|name| is_wanted(&name));
                wanted.push((tonic, is_open));
                is_open
            }
        };
        for led in self.dominants(now, |_| true, wants_name_in) {
            let Some(ranked) = (self.rank)(now) else { continue };
            for heard in ranked.as_heard().flat_map(|heard| ranked.over_each_bass(heard)) {
                let has = has(heard.chord(), led.key).filter(|&(has, _)| self.is_heard_so(ranked, has, &led));
                let Some((_, function)) = has else { continue };
                let name = Label::new(led.key, function.tonicized, heard.chord(), heard.bass());
                if !found.iter().any(|(other, _, _)| *other == name) {
                    found.push((name, *heard, led));
                }
            }
        }
        found
    }

    /// The dominants that go to their tonic, both ranked first in their key, to which the moment `now` leads, though it is heard first
    /// in another key. Only the keys that `is_open` lets in, given by their index, are looked for.
    pub fn resolved(&self, now: usize, is_open: impl Fn(usize) -> bool) -> Vec<LedTo> {
        let is_tonic = |shown| matches!(shown, Shown::Tonic(_));
        self.dominants(now, is_tonic, |ranked, tonic| {
            is_open(key_index(tonic.0, tonic.1)) && !ranked.is_first_in(tonic)
        })
    }

    /// The dominants to which the moment `now` leads, where they are shown as `is_meant` asks and `is_open` tells that their tonic, a
    /// pitch class and a mode, still matters to the readings of the moment.
    fn dominants(
        &self,
        now: usize,
        is_meant: impl Fn(Shown) -> bool,
        mut is_open: impl FnMut(&Ranked, (u8, Mode)) -> bool,
    ) -> Vec<LedTo> {
        let mut found: Vec<LedTo> = Vec::new();
        let later = (now + 1..self.slices.len()).take_while(|&last| self.is_same_phrase(last, now));
        let mut may_show = later
            .flat_map(|last| self.may_show(last).into_iter().map(move |(tonic, shown)| (last, tonic, shown)))
            .filter(|&(_, _, shown)| is_meant(shown))
            .peekable();
        if may_show.peek().is_none() {
            return found;
        }
        let Some(ranked) = (self.rank)(now) else { return found };
        for (last, tonic, shown) in may_show {
            if !is_open(ranked, tonic) || !self.may_lead(now, tonic, last) {
                continue;
            }
            for key in self.shows(last, tonic, shown) {
                let Some((dominant, place)) = self.leads(now, key, last) else { continue };
                let is_struck = |&at: &usize| {
                    let is_dominant = |label: &Label| is_dominant_of(label.chord(), key);
                    (self.rank)(at).is_some_and(|ranked| ranked.as_heard().any(is_dominant))
                };
                let struck = (dominant..=last).find(is_struck).unwrap_or(last);
                found.push(LedTo { key, dominant, struck, shown, place });
            }
        }
        found
    }

    /// Whether the chord may be heard as one that the key has in this way. Where the key wasn't heard before the chord, a borrowed chord
    /// that is heard first in the parallel key tells of that one, and an applied chord whose goal is heard first as a tonic belongs to
    /// the goal's key.
    fn is_heard_so(&self, ranked: &Ranked, has: Has, led: &LedTo) -> bool {
        let Place::JustBefore { after } = led.place else { return true };
        match has {
            Has::Own | Has::Chromatic => true,
            Has::Borrowed => !ranked.first_labels().any(|label| label.key.tonic == led.key.tonic),
            Has::OfDominant => {
                after == led.dominant
                    && (self.rank)(after).is_some_and(|goal| !goal.first_labels().any(is_tonic))
            }
        }
    }

    fn is_same_phrase(&self, at: usize, other: usize) -> bool {
        self.slices[at].phrase == self.slices[other].phrase
    }

    /// Whether the moment `now` may lead to a dominant of the tonic that the slice `last` ends, by the readings ranked already: at each
    /// slice on the way the key must have a chord heard there. This only saves ranking the readings at other slices in vain: `leads`
    /// asks for more.
    fn may_lead(&self, now: usize, tonic: (u8, Mode), last: usize) -> bool {
        let sounds = |&at: &usize| !self.slices[at].notes.is_empty();
        let may_pass = |ranked: Option<&Ranked>| ranked.is_some_and(|ranked| ranked.may_be_in(tonic));
        let is_first = |ranked: Option<&Ranked>| ranked.is_some_and(|ranked| ranked.is_first_in(tonic));
        (self.known)(last).is_none_or(is_first)
            && (now + 1..=last).filter(sounds).all(|at| (self.known)(at).is_none_or(may_pass))
    }

    /// The tonics, each a pitch class and a mode, whose dominant may be the chord that the slice `last` ends, and what would show it,
    /// judged from the notes alone.
    fn may_show(&self, last: usize) -> Vec<((u8, Mode), Shown)> {
        let mut found = Vec::new();
        let next = last + 1;
        if self.reaches_beat(next, last) {
            found.extend(self.falls_to(next).into_iter().map(|tonic| (tonic, Shown::Tonic(next))));
        }
        let Some(bass) = self.basses[last] else { return found };
        let tonic = pitch_class(bass - 1);
        if self.reaches_beat(next, last) {
            let rises_to = |mode: &Mode| {
                let sixth = if *mode == Mode::Major { 9 } else { 8 };
                self.basses[next].is_some_and(|bass| pitch_class(bass) == (tonic + sixth) % 12)
            };
            let has_leading_tone = (0..=last)
                .rev()
                .take_while(|&at| self.basses[at] == Some(bass))
                .any(|at| self.is_heard(at, tonic + 11));
            let modes =
                [Mode::Major, Mode::Minor].into_iter().filter(|mode| has_leading_tone && rises_to(mode));
            found.extend(modes.map(|mode| ((tonic, mode), Shown::Submediant(next))));
        }
        if last > 0 && self.basses[last - 1] == Some(bass) && self.is_same_phrase(last - 1, last) {
            // The tonic moves to the leading tone over the bass held.
            let has = |at: usize| (self.is_heard(at, tonic), self.is_heard(at, tonic + 11));
            let has_six_four = has(last - 1) == (true, false) && has(last) == (false, true);
            let modes = if has_six_four { self.modes_of(last - 1, tonic) } else { vec![] };
            found.extend(modes.into_iter().map(|tonic| (tonic, Shown::SixFour(last))));
        }
        let mut held = (0..=last).rev().take_while(|&at| self.basses[at] == Some(bass));
        if self.rests_after(last) && held.any(|at| self.is_heard(at, tonic + 11)) {
            found.extend([Mode::Major, Mode::Minor].map(|mode| ((tonic, mode), Shown::Rest(last))));
        }
        let is_over_dominant = |at: usize| self.basses[at].is_some_and(|bass| is_in_dominant(bass, tonic));
        let mut measure = self.measure_before(last + 1);
        if self.ends_measure(last)
            && self.measure_before(last + 1).last().is_some_and(is_over_dominant)
            && measure.any(|at| self.is_heard(at, tonic + 11))
        {
            found.extend([Mode::Major, Mode::Minor].map(|mode| ((tonic, mode), Shown::Measure(last))));
        }
        found
    }

    /// Whether the slice is on a beat and goes on with the phrase of the one before.
    fn reaches_beat(&self, at: usize, before: usize) -> bool {
        at < self.slices.len()
            && self.is_same_phrase(at, before)
            && self.slices[at].metric_level >= BEAT_LEVEL
    }

    fn is_heard(&self, at: usize, class: u8) -> bool {
        self.slices[at].notes.iter().any(|note| pitch_class(note.tpc) == class % 12)
    }

    /// Whether the slice is the last that sounds before a new group begins or the music ends.
    fn rests_after(&self, last: usize) -> bool {
        let next = (last + 1..self.slices.len()).find(|&next| !self.slices[next].notes.is_empty());
        !self.slices[last].notes.is_empty() && next.map_or(self.is_over, |next| self.begins_group[next])
    }

    /// The slices of the measure that end before the slice `end`, from the last back.
    fn measure_before(&self, end: usize) -> impl Iterator<Item = usize> {
        let slices = self.slices;
        (0..end).rev().take_while(move |&at| slices[at].measure == slices[end - 1].measure)
    }

    fn ends_measure(&self, last: usize) -> bool {
        self.slices.get(last + 1).map_or(self.is_over, |next| next.measure != self.slices[last].measure)
    }

    /// The tonic with the mode told by the third that sounds at the slice, or with both if none does.
    fn modes_of(&self, at: usize, tonic: u8) -> Vec<(u8, Mode)> {
        let thirds =
            [(Mode::Major, self.is_heard(at, tonic + 4)), (Mode::Minor, self.is_heard(at, tonic + 3))];
        let is_told = thirds.iter().any(|(_, sounds)| *sounds);
        let modes =
            thirds.into_iter().filter(|(_, sounds)| *sounds || !is_told).map(|(mode, _)| (tonic, mode));
        modes.collect()
    }

    /// The tonics, each a pitch class and a mode, whose triad may sound at the slice with a note of its dominant seventh in the bass
    /// before it, the leading tone heard over that bass or another such note, and its own root or third in the bass: only there can
    /// a dominant go to its tonic.
    fn falls_to(&self, at: usize) -> Vec<(u8, Mode)> {
        let Some(bass) = self.basses[at - 1] else { return vec![] };
        let is_after_dominant = |tonic: u8| {
            let is_over_it =
                |&over: &usize| self.basses[over].is_some_and(|bass| is_in_dominant(bass, tonic));
            let mut dominant = (0..at).rev().take_while(is_over_it);
            is_in_dominant(bass, tonic) && dominant.any(|over| self.is_heard(over, tonic + 11))
        };
        let is_bass = |tonic: u8, bass: Tpc| [0, 3, 4].contains(&((pitch_class(bass) + 12 - tonic) % 12));
        let may_be_tonic =
            |tonic: u8| self.is_heard(at, tonic) && self.basses[at].is_none_or(|bass| is_bass(tonic, bass));
        let tonics = (0..12).filter(|&tonic| may_be_tonic(tonic) && is_after_dominant(tonic));
        tonics.flat_map(|tonic| self.modes_of(at, tonic)).collect()
    }

    /// The keys on the tonic, in its mode, whose dominant is heard first in the key at the slice `last`, and shown to be that. It
    /// is in root position on the fifth degree, unless it goes to its tonic.
    fn shows(&self, last: usize, (tonic, mode): (u8, Mode), shown: Shown) -> Vec<Key> {
        let is_of = |key: Key| (pitch_class(key.tonic), key.mode) == (tonic, mode);
        let is_tonic = |label: &Label, key: Key| label.key == key && is_tonic(label) && label.inversion != 2;
        // What follows is judged first, as the cheaper to rule out.
        let goes_on = match shown {
            Shown::Tonic(at) | Shown::Submediant(at) => (self.rank)(at),
            _ => None,
        };
        if let Shown::Tonic(_) | Shown::Submediant(_) = shown
            && !goes_on.is_some_and(|here| here.first_labels().any(|label| is_of(label.key)))
        {
            return vec![];
        }
        let Some(here) = (self.rank)(last) else { return vec![] };
        let is_dominant = |label: &Label| {
            let is_dominant = label.tonicized.is_none() && is_dominant_of(label.chord(), label.key);
            is_of(label.key) && is_dominant
        };
        let on_fifth = |label: &Label| is_dominant(label) && is_on_fifth(label);
        let dominants = here.first_labels().filter(|label| match shown {
            Shown::Tonic(_) => is_dominant(label),
            _ => on_fifth(label) && label.inversion == 0,
        });
        let is_shown = |label: &Label| match shown {
            Shown::Tonic(_) => {
                goes_on.is_some_and(|goes_on| goes_on.first_labels().any(|tonic| is_tonic(tonic, label.key)))
            }
            Shown::Submediant(_) => goes_on
                .is_some_and(|goes_on| goes_on.first_labels().any(|other| is_submediant(other, label.key))),
            Shown::SixFour(at) => (self.rank)(at - 1).is_some_and(|before| {
                before
                    .as_heard()
                    .any(|before| is_six_four(before, label.key) && before.quality == triad_of(mode))
            }),
            // "With a seventh, the dominant wants to move on" (docs/design/listener-state.md).
            Shown::Rest(_) => label.quality == Quality::Major,
            Shown::Measure(last) => self.measure_before(last + 1).all(|at| {
                (self.rank)(at).is_some_and(|ranked| {
                    ranked.first_labels().any(|other| other.key == label.key && on_fifth(other))
                })
            }),
        };
        let mut keys: Vec<Key> = dominants.filter(|label| is_shown(label)).map(|label| label.key).collect();
        keys.dedup();
        keys
    }

    /// Where the dominant of `key` that the slice `last` ends begins, and how the moment `now` leads to it, if it does: every chord
    /// from it on is heard first in the key, or may lead to its dominant.
    fn leads(&self, now: usize, key: Key, last: usize) -> Option<(usize, Place)> {
        let is_dominant = |label: &Label| is_six_four(label, key) || is_dominant_of(label.chord(), key);
        let back = |from: usize| (0..from).rev().take_while(move |&at| self.is_same_phrase(at, last));
        let rank = |at: usize| (self.rank)(at);
        let dominant = back(last + 1)
            .take_while(|&at| rank(at).is_some_and(|ranked| ranked.as_heard().any(is_dominant)))
            .last()?;
        if dominant <= now {
            return None;
        }
        let led = |place| Some((dominant, place));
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

/// The names that the chords heard may have in the keys on the tonic, however it is spelled, as chords that lead to its dominant.
fn names_in((tonic, mode): (u8, Mode), ranked: &Ranked) -> impl Iterator<Item = Label> + '_ {
    let heard = ranked.as_heard().flat_map(|heard| ranked.over_each_bass(heard));
    heard.flat_map(move |heard| {
        let tonics =
            (heard.root - REACH..=heard.root + REACH).filter(move |&other| pitch_class(other) == tonic);
        tonics.filter_map(move |tonic| {
            let key = Key::new(tonic, mode);
            let (_, function) = has(heard.chord(), key)?;
            Some(Label::new(key, function.tonicized, heard.chord(), heard.bass()))
        })
    })
}

/// The keys that have a chord as one that may lead to their dominant (`has`), as a bit set by `key_index`.
pub(super) fn keys_having(chord: Chord) -> u32 {
    static BY_QUALITY: ByQuality = [const { OnceLock::new() }; _];
    keys_where(chord, &BY_QUALITY, |chord, key| has(chord, key).is_some())
}

/// The keys in which a chord may stand between another and the dominant that it leads to, or as that dominant or the six-four before
/// it (`Music::leads`), as a bit set by `key_index`.
pub(super) fn keys_leading(chord: Chord) -> u32 {
    static BY_QUALITY: ByQuality = [const { OnceLock::new() }; _];
    keys_where(chord, &BY_QUALITY, |chord, key| {
        let is_on_tonic = chord.root == key.tonic && look_back::is_triad(chord.quality);
        is_on_tonic || is_dominant_of(chord, key) || has(chord, key).is_some()
    })
}

/// The chord of a reading, heard in the key `before`, if the key that it leads into has it too, each key given by its index
/// (docs/design/listener-state.md, "Which chords the new key takes in"). None where
/// - the two keys share their tonic: "the term change of mode, or mode mixture, is used instead" of modulation (Kostka, Payne and
///   Almén 2023, p. 300), and the tonic tells the mode (`look_back::Arrival::Mode`);
/// - the chord is a six-four, which mostly decorates the chord around it or its bass (pp. 134–138);
/// - the key has it only as applied to its dominant, which "has not taken place" as a change of tonic (p. 256): it is as good a
///   dominant of its own goal.
///
/// A diminished seventh chord sounds alike on each of its notes, and is given on the one that the key has as its root.
pub(super) fn common_chord(label: &Label, before: usize, key: usize) -> Option<Chord> {
    if before == look_back::parallel(key) || look_back::is_triad(label.quality) && label.inversion == 2 {
        return None;
    }
    let roots = if label.quality == Quality::DiminishedSeventh { 4 } else { 1 };
    let mut alike = (0..roots).map(|at| Chord::new(label.root - 3 * at, label.quality));
    alike.find(|&chord| keys_owning(chord) >> key & 1 == 1)
}

/// The keys that have a chord otherwise than as one applied to their dominant (`has`), as a bit set by `key_index`.
fn keys_owning(chord: Chord) -> u32 {
    static BY_QUALITY: ByQuality = [const { OnceLock::new() }; _];
    keys_where(chord, &BY_QUALITY, |chord, key| {
        has(chord, key).is_some_and(|(has, _)| has != Has::OfDominant)
    })
}

/// The keys found for the chord of each quality on the root 0.
type ByQuality = [OnceLock<u32>; Quality::Other as usize + 1];

/// The keys that stand to a chord as `is_so` says, however their tonics are spelled, as a bit set by `key_index`. That must depend only on
/// the interval between root and tonic, so it is asked once for each quality.
fn keys_where(chord: Chord, found: &ByQuality, is_so: impl Fn(Chord, Key) -> bool) -> u32 {
    let find = || {
        let on_zero = Chord::new(0, chord.quality);
        let keys = [Mode::Major, Mode::Minor]
            .into_iter()
            .flat_map(|mode| (-REACH..=REACH).map(move |tonic| Key::new(tonic, mode)));
        let above = |key: Key| (pitch_class(key.tonic) + 12 - pitch_class(0)) % 12;
        keys.filter(|&key| is_so(on_zero, key)).fold(0, |set, key| set | 1 << key_index(above(key), key.mode))
    };
    let on_zero = *found[chord.quality as usize].get_or_init(find);
    let above = 2 * u32::from((pitch_class(chord.root) + 12 - pitch_class(0)) % 12);
    (on_zero << above | on_zero >> (KEYS as u32 - above)) & ((1 << KEYS) - 1)
}

/// Whether the note belongs to the dominant seventh chord of the tonic.
fn is_in_dominant(note: Tpc, tonic: u8) -> bool {
    [7, 11, 2, 5].contains(&((pitch_class(note) + 12 - tonic) % 12))
}

/// Whether the root is the key's fifth degree, as that of a dominant that is no leading-tone chord is.
fn is_on_fifth(label: &Label) -> bool {
    pitch_class(label.root) == pitch_class(label.key.tonic + 1)
}

fn is_tonic(label: &Label) -> bool {
    label.tonicized.is_none() && label.root == label.key.tonic && label.quality == triad_of(label.key.mode)
}

/// Whether the reading is the key's triad on the sixth degree, in root position, which holds two notes of the tonic.
fn is_submediant(label: &Label, key: Key) -> bool {
    let (root, quality) = match key.mode {
        Mode::Major => (key.tonic + 3, Quality::Minor),
        Mode::Minor => (key.tonic - 4, Quality::Major),
    };
    label.key == key
        && label.tonicized.is_none()
        && label.chord() == Chord::new(root, quality)
        && label.inversion == 0
}

fn triad_of(mode: Mode) -> Quality {
    if mode == Mode::Major { Quality::Major } else { Quality::Minor }
}

/// Whether the chord is a six-four on the tonic of the key, whichever key names it.
fn is_six_four(label: &Label, key: Key) -> bool {
    label.inversion == 2 && label.root == key.tonic && look_back::is_triad(label.quality)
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
        const NAMES: [&str; 13] = ["F", "C", "G", "D", "A", "E", "B", "F#", "C#", "G#", "D#", "A#", "Bb"];
        let name =
            |note: Tpc| *NAMES.iter().find(|name| tpc_from_name(name) == Some(note)).expect("a note named");
        label.chord().members().map(name).collect()
    }

    /// The names that the chords of the slice `now` are given, where each slice has the readings given, the first ranked first and
    /// each in root position.
    fn names(readings: &[Vec<Label>], now: usize) -> Vec<(String, Place)> {
        found(readings, now).into_iter().map(|(name, led)| (name, led.place)).collect()
    }

    /// Those names, each with what shows it.
    fn found(readings: &[Vec<Label>], now: usize) -> Vec<(String, LedTo)> {
        let sounding: Vec<Vec<&str>> = readings.iter().map(|labels| notes(&labels[0])).collect();
        let slices = beats(&sounding.iter().map(Vec::as_slice).collect::<Vec<_>>());
        let basses: Vec<Option<Tpc>> = readings.iter().map(|labels| Some(labels[0].bass())).collect();
        let ranked: Vec<Ranked> = readings.iter().map(|labels| first_of(labels)).collect();
        let begins_group = vec![false; slices.len()];
        let rank = |at: usize| ranked.get(at);
        let music = Music {
            slices: &slices,
            basses: &basses,
            begins_group: &begins_group,
            is_over: true,
            rank,
            known: |at| Some(rank(at)),
        };
        let told = |(name, _, led): (Label, Label, LedTo)| {
            (format!("{} in {}", name.figure(), name.key.name()), led)
        };
        music.names(now, &|_| true).into_iter().map(told).collect()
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
    fn a_chord_offered_over_two_basses_is_named_over_both() {
        let mut music = after(reading(E, None, ("E", Quality::Minor)), &[f_major()], close_in_e());
        let third = Label::new(f_major().key, None, f_major().chord(), tpc_from_name("A").expect("a note"));
        music[1].push(third);
        let named: Vec<String> = names(&music, 1).into_iter().map(|(name, _)| name).collect();
        assert_eq!(named, ["bII in e", "bII6 in e"]);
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
    fn a_borrowed_chord_opens_a_key_unless_it_is_heard_in_the_parallel_one() {
        let close =
            [("B", Quality::DominantSeventh), ("E", Quality::Major)].map(|c| vec![reading(E_MAJOR, None, c)]);
        let c_major = reading(C, None, ("C", Quality::Major));
        let a_minor = |key| reading(key, None, ("A", Quality::Minor));
        let heard = after(reading(E_MAJOR, None, ("E", Quality::Major)), &[a_minor(A)], close.clone());
        assert_eq!(names(&heard, 1), [("iv in E".to_string(), Place::Between { before: 0, after: 2 })]);
        let just_before = [("iv in E".to_string(), Place::JustBefore { after: 2 })];
        assert_eq!(names(&after(c_major, &[a_minor(A)], close.clone()), 1), just_before);
        assert_eq!(names(&after(c_major, &[a_minor(E)], close), 1), []);
    }

    #[test]
    fn a_neapolitan_before_a_dominant_on_which_the_music_ends_is_named_in_its_key() {
        let rest = vec![reading(E, None, ("B", Quality::Major))];
        let music = [vec![reading(C, None, ("C", Quality::Major))], vec![f_major()], rest];
        assert_eq!(names(&music, 1), [("bII in e".to_string(), Place::JustBefore { after: 2 })]);
        let moves_on = vec![reading(E, None, ("B", Quality::DominantSeventh))];
        let music = [vec![reading(C, None, ("C", Quality::Major))], vec![f_major()], moves_on];
        assert_eq!(names(&music, 1), []);
    }

    #[test]
    fn a_neapolitan_before_a_six_four_that_goes_to_the_dominant_is_named_in_its_key() {
        let e_minor = reading(A, None, ("E", Quality::Minor));
        let fifth = tpc_from_name("B").expect("a note");
        let six_four = Label::new(e_minor.key, None, e_minor.chord(), fifth);
        let dominant = reading(E, None, ("B", Quality::DominantSeventh));
        let c_major = reading(C, None, ("C", Quality::Major));
        let e_minor = reading(E, None, ("E", Quality::Minor));
        let music = [vec![c_major], vec![f_major()], vec![six_four], vec![dominant]];
        for music in [music.to_vec(), [&music[..], &[vec![e_minor]]].concat()] {
            let [(name, led)] = &found(&music, 1)[..] else { panic!("one name") };
            assert_eq!((name.as_str(), led.place), ("bII in e", Place::JustBefore { after: 2 }));
            assert_eq!((led.dominant, led.struck), (2, 3), "the six-four delays the dominant");
        }
    }

    #[test]
    fn an_applied_chord_opens_a_key_unless_its_goal_is_heard_as_a_tonic() {
        let c_major = reading(C, None, ("C", Quality::Major));
        let f_sharp = reading(("B", Mode::Minor), None, ("F#", Quality::Major));
        let just_before = [("V/V in e".to_string(), Place::JustBefore { after: 2 })];
        assert_eq!(names(&after(c_major, &[f_sharp], close_in_e()), 1), just_before);
        let b_major = reading(("B", Mode::Major), None, ("B", Quality::Major));
        let close = [vec![b_major], vec![reading(E, None, ("B", Quality::DominantSeventh))]];
        let mut music = after(c_major, &[f_sharp], close);
        music.push(vec![reading(E, None, ("E", Quality::Minor))]);
        assert_eq!(names(&music, 1), []);
    }

    /// The chord of a reading in the key `before` that the key `key` has too.
    fn shared(label: Label, before: (&str, Mode), key: (&str, Mode)) -> Option<Chord> {
        let index = |(tonic, mode): (&str, Mode)| key_index(pitch_class(tpc_from_name(tonic).unwrap()), mode);
        common_chord(&label, index(before), index(key))
    }

    #[test]
    fn a_chord_may_be_borrowed_in_the_key_it_leads_into() {
        let f_minor = reading(("Ab", Mode::Major), None, ("F", Quality::Minor));
        assert_eq!(shared(f_minor, ("Ab", Mode::Major), C), Some(f_minor.chord()));
    }

    #[test]
    fn a_change_of_mode_has_no_common_chord() {
        assert_eq!(shared(reading(E, None, ("A", Quality::Minor)), E, E_MAJOR), None);
    }

    #[test]
    fn a_six_four_is_no_common_chord() {
        let a_minor = reading(C, None, ("A", Quality::Minor));
        let over = |inversion| shared(Label { inversion, ..a_minor }, C, E);
        assert_eq!([0, 1, 2].map(|inversion| over(inversion).is_some()), [true, true, false]);
    }

    #[test]
    fn a_chord_applied_to_the_dominant_is_no_common_chord() {
        let f_sharp = reading(("B", Mode::Minor), None, ("F#", Quality::Major));
        assert_eq!(shared(f_sharp, ("B", Mode::Minor), E), None);
    }

    /// F𝄪–A♯–C♯–E in G♯ minor is A♯–C♯–E–G♮ in B major.
    #[test]
    fn a_diminished_seventh_is_common_on_the_note_that_is_its_root_in_the_key_it_leads_into() {
        let (g_sharp, b) = (("G#", Mode::Minor), ("B", Mode::Major));
        let leading = reading(g_sharp, None, ("F##", Quality::DiminishedSeventh));
        let root = shared(leading, g_sharp, b).map(|chord| chord.root);
        assert_eq!(root, tpc_from_name("A#"));
    }

    #[test]
    fn the_sets_of_keys_hold_those_that_the_chord_is_asked_of() {
        use crate::theory::chord::QUALITIES;
        let index = |key: Key| key_index(pitch_class(key.tonic), key.mode);
        for (quality, root) in
            QUALITIES.into_iter().flat_map(|quality| (-3..9).map(move |root| (quality, root)))
        {
            let chord = Chord::new(root, quality);
            let mut having = 0;
            for key in
                (-20..20).flat_map(|tonic| [Mode::Major, Mode::Minor].map(|mode| Key::new(tonic, mode)))
            {
                let has_it = has(chord, key).is_some();
                having |= u32::from(has_it) << index(key);
                if has_it || is_dominant_of(chord, key) {
                    assert_eq!(keys_leading(chord) >> index(key) & 1, 1, "{chord:?} in {}", key.name());
                }
            }
            assert_eq!(keys_having(chord), having, "{chord:?}");
        }
    }

    #[test]
    fn a_chord_that_the_key_cannot_name_ends_the_way_back() {
        let e_flat = reading(("Bb", Mode::Major), None, ("Bb", Quality::Major));
        let music = after(reading(E, None, ("E", Quality::Minor)), &[f_major(), e_flat], close_in_e());
        assert_eq!(names(&music, 1), []);
    }
}
