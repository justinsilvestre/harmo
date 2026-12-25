//! The keys that the music has left behind for the key of a cadence, as every listener hears them (docs/design/listener-state.md,
//! "A key left behind"). They follow from the notes and from the cadences heard, by the events of
//! `rules::key::left_behind`, and decide only what is offered: no history ends by them.

use super::key_set::KeySet;
use crate::rules::key::left_behind::ChordsStated;
use crate::score::slicing::Slice;
use crate::theory::key::{Key, Mode};

/// What the listener remembers after a slice of the keys held before the last cadence. Both modes of a tonic are one key
/// here, which its major key stands for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeysBehind {
    /// The key of the last cadence heard in a local tonic.
    pub cadence: Option<Key>,
    /// The keys left behind: a cadence in another key has been heard, and the music has gone on in it.
    pub left: KeySet,
    /// The keys that show themselves again at the slice, having been left behind.
    pub back: KeySet,
    /// Every key that some history has held established.
    held: KeySet,
    /// The keys held as a cadence arrived in another, which have not shown themselves again since.
    cadenced_outside: KeySet,
    /// The keys that the last chord stated led to, while no other chord has followed but their tonic.
    led_to: KeySet,
}

/// What a slice adds: the keys that histories hold established, and the key of a cadence that arrives.
#[derive(Clone, Copy, Debug, Default)]
pub struct Established {
    pub keys: KeySet,
    pub cadence: Option<Key>,
}

impl KeysBehind {
    /// Returns what the listener remembers once a slice is heard.
    pub fn after(self, slice: &Slice, established: &Established) -> KeysBehind {
        let chords = ChordsStated::by(&slice.notes);
        let held = established.keys.iter().map(tonic_of).collect::<KeySet>().union(self.held);
        let before = KeysBehind { held, back: KeySet::default(), ..self };
        let now = match (established.cadence, self.cadence) {
            (Some(arriving), _) => before.after_cadence(arriving),
            (None, Some(cadence)) if !chords.is_none() => before.after_chords(&chords, cadence),
            _ => before,
        };
        if chords.is_none() {
            return now;
        }
        let leads = |&key: &Key| {
            chords.lead_to(key.tonic) || self.led_to.contains(key) && chords.are_tonic(key.tonic)
        };
        KeysBehind { led_to: held.iter().filter(leads).collect(), ..now }
    }

    /// A cadence arrives in `arriving`.
    fn after_cadence(self, arriving: Key) -> KeysBehind {
        let it = KeySet::one(tonic_of(arriving));
        KeysBehind {
            cadence: Some(arriving),
            left: self.left.without(it),
            back: self.left.intersection(it),
            cadenced_outside: self.held.without(it),
            ..self
        }
    }

    /// The notes state chords after a cadence in `cadence`: a key held before it shows itself again, or is left behind where
    /// the music goes on in the key of the cadence.
    fn after_chords(self, chords: &ChordsStated, cadence: Key) -> KeysBehind {
        let others = self.held.without(KeySet::one(tonic_of(cadence)));
        let shows = |key: &Key| chords.show_again(key.tonic, cadence, self.led_to.contains(*key));
        let shown: KeySet = others.iter().filter(shows).collect();
        let cadenced_outside = self.cadenced_outside.without(shown);
        let goes_on = cadenced_outside.iter().filter(|key| chords.go_on_from(key.tonic, cadence));
        KeysBehind {
            left: self.left.without(shown).union(goes_on.collect()),
            back: self.left.intersection(shown),
            cadenced_outside,
            ..self
        }
    }

    /// Whether the key is left behind, so that a chord named in it is withheld beside the key of the cadence.
    ///
    /// Only a minor key is. The raised seventh "is so important in establishing a minor key" that a strongly emphasized
    /// subtonic "can undermine a minor key tonality" (Burstein and Straus 2016, p. 300), so a minor key fades where the music
    /// goes on without its own leading tone. A major key keeps its leading tone in its own scale:
    /// its tritone "occurs in only one major key" (Aldwell, Schachter and Cadwallader 2019, p. 31).
    ///
    /// A key a fifth from that of the cadence is not left behind either: the tonic of one is the dominant of the other, so that
    /// a chord has "a double meaning: I of V and V of I" (Aldwell, Schachter and Cadwallader 2019, p. 252). That the same
    /// holds of the subdominant is our inference.
    pub fn has_left(&self, key: Key) -> bool {
        let is_fifth_away = |cadence: Key| (cadence.tonic - key.tonic).abs() == 1;
        key.mode == Mode::Minor
            && self.left.contains(tonic_of(key))
            && !self.cadence.is_some_and(is_fifth_away)
    }

    /// Whether the key shows itself again at the slice.
    pub fn is_back(&self, key: Key) -> bool {
        self.back.contains(tonic_of(key))
    }
}

/// The major key on the key's tonic, which stands for both modes.
fn tonic_of(key: Key) -> Key {
    Key::new(key.tonic, Mode::Major)
}
