//! The keys a listener holds in play, told apart from how one interpretation names its chords: the key held, and
//! another key in play as a local tonic while no cadence has confirmed it (docs/design/listener-state.md, "Another
//! key in play").
//!
//! A history that hears a span as a modulation to X and one that hears it as a tonicization of X within K name its
//! chords differently, but both hold "a local tonic X, heard within K" (Kostka, Payne and Almén 2023, p. 298:
//! whether such a span modulates or tonicizes is left to the listener). So the keys in play are derived from the
//! chords and notes alone, by the events of `rules::key::in_play`: a sign brings X in, a cadence in X confirms it
//! and drops K, and X's span ends where the music goes on in K. A sign of a third key replaces X. Nothing else
//! ends a key in play: no source gives a time after which it lapses (decision 3).
//!
//! Before any key is established, the key a history holds is its opening reading, one of the keys whose scale holds
//! the notes so far (Temperley 2001, pp. 169, 181), until a sign of it settles it: its tonic after its dominant.

use crate::engine::model::KeySegment;
use crate::rules::key::in_play::{
    Heard, Lead, cadence, ends_a_phrase, goes_on_in, is_local_tonic, is_tonic_triad, lead_of, new_key,
    settle_mode,
};
use crate::rules::key::opening::holds_notes_so_far;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};

/// The keys in play for a listener at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyPlay {
    /// The key established, or the opening reading while `opening` holds.
    pub established: Key,
    /// Another key in play as a local tonic, unconfirmed.
    pub in_play: Option<Key>,
    /// Whether the key established is still an opening reading that no sign has settled.
    pub opening: bool,
    /// What the chord heard last leads to as a dominant. It follows from the chord, so it keeps no two
    /// listeners apart who hear the same chord.
    pub lead: Option<Lead>,
}

/// The keys in play at a slice of a chord, with the dominant heard before the chord while the chord may still be
/// its goal: an expectation open, "a dominant whose goal has not yet been heard" (docs/design/listener-state.md).
/// The keys in play at the next slice of the same chord follow from these and the notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeysNow {
    pub play: KeyPlay,
    pub awaited: Option<Lead>,
}

impl KeysNow {
    /// The keys in play as a chord opens after a chord heard with `play`: the dominant awaited is what that chord
    /// leads to, where the new chord may be its goal.
    pub fn opening(play: KeyPlay, chord: Chord) -> KeysNow {
        KeysNow { play, awaited: play.lead.filter(|lead| may_be_goal(lead, chord)) }
    }

    /// Returns the keys in play once `segment` is heard as far as it has reached, after these at the slice before,
    /// within the same chord or as it opens.
    pub fn after(self, segment: &KeySegment, slices: &[Slice]) -> KeysNow {
        let play = KeyPlay { lead: self.awaited, ..self.play }.after(segment, slices);
        KeysNow { play, awaited: self.awaited }
    }
}

/// Reports whether the chord may be the goal of the dominant before it: a major or minor triad on the tonic the
/// dominant leads to. Only such a chord completes the events that read a dominant (`rules::key::in_play`).
fn may_be_goal(lead: &Lead, chord: Chord) -> bool {
    lead.goal == chord.root && matches!(chord.quality, Quality::Major | Quality::Minor)
}

impl KeyPlay {
    /// The keys in play before the first chord of a history whose opening reading is `key`.
    pub fn opening(key: Key) -> KeyPlay {
        KeyPlay { established: key, in_play: None, opening: true, lead: None }
    }

    /// Returns the keys in play once `segment` is heard.
    ///
    /// The tonic triad of the key in play, in either mode, keeps that key in play and settles its mode: a change
    /// of mode "is no modulation" (Kostka, Payne and Almén 2023, p. 300). A cadence confirms the key in play only
    /// where that key was in play before its tonic arrived: the cadential progression is one "in the key held"
    /// (docs/design/listener-state.md, "A cadence under way"), and the applied dominant that brings a key in with
    /// its tonic tonicizes it, and "a tonicized region does not receive cadential confirmation" (Caplin 2024,
    /// p. 591).
    pub fn after(self, segment: &KeySegment, slices: &[Slice]) -> KeyPlay {
        let (chord, bass, members) =
            (segment.heard.chord, segment.heard.bass_tpc(), segment.heard.members_heard);
        let heard = Heard { chord, members, bass, slices, index: segment.heard.start as usize };
        let mut play = KeyPlay { lead: lead_of(chord, bass, members), ..self };
        play.opening &= !settles(self.lead, &heard, self.established);
        let (held, local) = (self.established, self.in_play);
        let own_tonic = local.is_some_and(|local| is_local_tonic(&heard, local));
        let entered = new_key(held, local, self.lead, &heard).filter(|_| !own_tonic);
        let kept = local.filter(|&local| own_tonic || !goes_on_in(held, local, self.lead, &heard));
        play.in_play = entered.or(kept).map(|local| settle_mode(local, &heard));
        match cadence(self.lead, &heard).filter(|_| ends_a_phrase(&heard)) {
            Some(key) if local.is_some_and(|local| local.tonic == key.tonic) => {
                KeyPlay { established: key, in_play: None, opening: false, ..play }
            }
            Some(key) if key.tonic == held.tonic => KeyPlay { in_play: None, opening: false, ..play },
            _ => play,
        }
    }

    /// Reports whether the key's tonic is the tonic of a key in play.
    pub fn holds(&self, key: Key) -> bool {
        self.established.tonic == key.tonic || self.in_play.is_some_and(|local| local.tonic == key.tonic)
    }
}

/// Reports whether the chord settles the opening reading on `key`: its tonic triad after a dominant of it, where
/// the dominant is not a major triad whose own key's scale holds every note so far. A C major arpeggio "clearly
/// implies C major, yet all of these pitches are also present in G major and F major" (Temperley 2001, p. 182),
/// and a tonic followed by its subdominant is no sign of the subdominant's key, so G then C settles neither G nor C
/// while both scales hold the notes.
fn settles(lead: Option<Lead>, heard: &Heard, key: Key) -> bool {
    let Some(lead) = lead.filter(|lead| lead.goal == key.tonic) else { return false };
    let dominant_key = Key::new(lead.root, Mode::Major);
    let is_ambiguous = lead.triad && holds_notes_so_far(dominant_key, heard.slices, heard.index);
    is_tonic_triad(heard, key) && !is_ambiguous
}
