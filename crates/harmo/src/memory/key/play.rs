//! The keys a listener holds in play, told apart from how one interpretation names its chords: the key held, and
//! another key in play as a local tonic while no cadence has confirmed it (docs/design/listener-state.md, "Another
//! key in play").
//!
//! A history that hears a span as a modulation to X and one that hears it as a tonicization of X within K name its
//! chords differently, but both hold "a local tonic X, heard within K" (Kostka, Payne and Almén 2023, p. 298:
//! whether such a span modulates or tonicizes is left to the listener). So the keys in play are derived from the
//! chords and notes alone, by the events of `rules::key::in_play`: a sign brings X in, a cadence in X confirms it
//! and drops K once a new group is heard to begin after its arrival, and X's span ends where the music goes on in
//! K. A sign of a third key replaces X. Nothing else ends a key in play: no source gives a time after which it
//! lapses (decision 3).
//!
//! Before any key is established, the key a history holds is its opening reading, one of the keys whose scale holds
//! the notes so far (Temperley 2001, pp. 169, 181), until a sign of it settles it: its tonic after its dominant.

use crate::engine::model::KeySegment;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::pitch::Tpc;
use crate::rules::key::group_boundary::begins_group;
use crate::rules::key::in_play::{
    Heard, Lead, Sign, cadence, goes_on_in, is_local_tonic, is_tonic_triad, lead_of, settle_mode,
    sign_of_new_key,
};
use crate::rules::key::opening::holds_notes_so_far;
use crate::rules::key::sign::has_accidental_ahead;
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
    /// Whether a cadence in the key in play has arrived and whether it ends a group is not yet heard: the
    /// question of "I–V–I as a cadence or a prolonged tonic" held open (docs/design/listener-state.md,
    /// decision 15), with the key established still held as the key a return goes back to.
    pub cadence_open: bool,
    /// What the chord heard last leads to as a dominant. It follows from the chord, so it keeps no two
    /// listeners apart who hear the same chord.
    pub lead: Option<Lead>,
    /// Where an applied chord brought the key in play in, how far the music has gone past it.
    pub tonicized: Tonicized,
}

/// How far the music has gone past the applied chord that brought the key in play in. An applied chord
/// tonicizes "the chord being tonicized" (Kostka, Payne and Almén 2023, p. 256), which is still "heard in relation
/// to the home tonic" (Caplin 2024, p. 121, note 198): its local tonic lasts through the applied chord and the chord
/// it resolves to, its goal or, in a deceptive resolution, a chord named in relation to the goal (KPA p. 286). A
/// dominant foreign to the key held whose goal the key held does not name alone is an applied chord too, and its
/// goal, heard after it, brings the goal's key in at its resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tonicized {
    /// The key in play came in by another sign, or no key is in play.
    No,
    /// The applied chord, on this root, still sounds.
    AtApplied(Tpc),
    /// The chord after the applied chord, on this root, sounds.
    AtResolution(Tpc),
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
        let awaited = play.lead.filter(|lead| may_be_goal(lead, chord));
        let keep_all = is_on(Alternative::AwaitedWhole);
        let awaited = awaited.map(|lead| match keep_all {
            true => Lead { diatonic: lead.awaited(play.established, play.opening).diatonic, ..lead },
            false => lead.awaited(play.established, play.opening),
        });
        KeysNow { play, awaited }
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
        KeyPlay {
            established: key,
            in_play: None,
            opening: true,
            cadence_open: false,
            lead: None,
            tonicized: Tonicized::No,
        }
    }

    /// Returns the keys in play once `segment` is heard.
    ///
    /// The tonic triad of the key in play, in either mode, keeps that key in play and settles its mode: a change
    /// of mode "is no modulation" (Kostka, Payne and Almén 2023, p. 300). A cadence in the key in play counts only
    /// where that key was in play before its tonic arrived: the cadential progression is one "in the key held"
    /// (docs/design/listener-state.md, "A cadence under way"), and the applied dominant that brings a key in with
    /// its tonic tonicizes it, and "a tonicized region does not receive cadential confirmation" (Caplin 2024,
    /// p. 591).
    ///
    /// Such a cadence confirms the key in play only once a new group is heard to begin after its arrival, while
    /// its tonic still sounds or as the next chord begins (`settle`): a cadence "would usually be the final event
    /// in the group" (Caplin 2024, p. 16), and "subphrases frequently end with progressions that could be
    /// cadences" (Kostka, Payne and Almén 2023, p. 151). Until then the key held stays, so that a return to it
    /// may still be heard.
    pub fn after(self, segment: &KeySegment, slices: &[Slice]) -> KeyPlay {
        let (chord, bass, members) =
            (segment.heard.chord, segment.heard.bass_tpc(), segment.heard.members_heard);
        let heard = Heard { chord, members, bass, slices, index: segment.heard.start as usize };
        let at = slice_reached(segment, slices);
        let before = self.settle(slices, at, heard.index);
        let before = match at == heard.index {
            true => before.past_applied(chord, bass),
            false => before,
        };
        let mut play = KeyPlay { lead: lead_of(chord, bass, members), ..before };
        play.opening &= !settles(before.lead, &heard, before.established);
        let (held, local) = (before.established, before.in_play);
        let own_tonic = local.is_some_and(|local| is_local_tonic(&heard, local));
        let sign = sign_of_new_key(held, local, before.lead, &heard).filter(|_| !own_tonic);
        let kept = local.filter(|&local| own_tonic || !goes_on_in(held, local, before.lead, &heard));
        play.in_play = sign.map(|(key, _)| key).or(kept).map(|local| settle_mode(local, &heard));
        let lapses = !is_on(Alternative::LocalUntilReturn);
        play.tonicized = match sign {
            Some((_, Sign::Applied)) if lapses => Tonicized::AtApplied(chord.root),
            Some((key, Sign::TonicAfterDominant)) if lapses && !is_relative_major(key, held) => {
                Tonicized::AtResolution(chord.root)
            }
            Some(_) => Tonicized::No,
            None if kept.is_some() => before.tonicized,
            None => Tonicized::No,
        };
        play.cadence_open &=
            play.in_play.is_some_and(|now| local.is_some_and(|local| local.tonic == now.tonic));
        match cadence(before.lead, &heard) {
            Some(key) if local.is_some_and(|local| local.tonic == key.tonic) => {
                let open = KeyPlay { in_play: Some(key), cadence_open: true, opening: false, ..play };
                match is_on(Alternative::ConfirmAtArrival) {
                    true => open.confirmed(),
                    false => open,
                }
            }
            Some(key) if key.tonic == held.tonic => KeyPlay {
                in_play: None,
                cadence_open: false,
                opening: false,
                tonicized: Tonicized::No,
                ..play
            },
            _ => play,
        }
    }

    /// Returns the keys in play once slice `at` of the chord that begins on `chord_start` is heard, where a cadence
    /// is open: the key in play confirmed where a new group begins at `at`, unless a note of the key held that the
    /// key in play lacks sounds within the look-ahead; and the cadence no longer open where the next chord begins
    /// without a new group, its arrival heard as no group's end.
    ///
    /// Upon hearing the immediate return to the home key after a cadence in the dominant's key, "we can readily
    /// reinterpret" its tonic as the home key's dominant (Caplin 2024, p. 121), the return marked by "the seventh
    /// added to the B♭ harmony": the cadence then confirms nothing, and the chord of the key held ends the span.
    pub fn settle(self, slices: &[Slice], at: usize, chord_start: usize) -> KeyPlay {
        match self.in_play {
            Some(local) if self.cadence_open && begins_group(slices, at) => {
                if has_accidental_ahead(local, self.established, slices, at) {
                    KeyPlay { cadence_open: false, ..self }
                } else {
                    self.confirmed()
                }
            }
            _ if at == chord_start => KeyPlay { cadence_open: false, ..self },
            _ => self,
        }
    }

    /// Returns the keys in play as `chord` begins over `bass` after an applied chord: the chord after it is its
    /// resolution, and the local tonic it brought in lapses as the chord after that begins, unless a cadence in
    /// that key is open. A further sign of the key brings it in again (`rules::key::in_play`).
    ///
    /// Only a change of root moves on: the same chord struck again, or heard again over another bass, is the same
    /// harmony. A six-four over the root of the local tonic delays the resolution and does not stand for it: "the
    /// cadential I64 stands for the V that it is delaying" (Kostka, Payne and Almén 2023, p. 286).
    fn past_applied(self, chord: Chord, bass: Tpc) -> KeyPlay {
        if self.cadence_open || is_on(Alternative::LapseAtAnyChord) && self.tonicized != Tonicized::No {
            return self.past_applied_at_any_chord(chord);
        }
        let delays = self.in_play.is_some_and(|local| bass == local.tonic && bass == chord.root + 1);
        match self.tonicized {
            Tonicized::AtApplied(root) if root != chord.root && !delays => {
                KeyPlay { tonicized: Tonicized::AtResolution(chord.root), ..self }
            }
            Tonicized::AtResolution(root) if root != chord.root => {
                KeyPlay { in_play: None, tonicized: Tonicized::No, ..self }
            }
            _ => self,
        }
    }

    /// Returns what `past_applied` returned before it read the chord: any chord that begins moves on, on the trial
    /// of its alternative.
    fn past_applied_at_any_chord(self, chord: Chord) -> KeyPlay {
        if self.cadence_open {
            return self;
        }
        match self.tonicized {
            Tonicized::No => self,
            Tonicized::AtApplied(_) => KeyPlay { tonicized: Tonicized::AtResolution(chord.root), ..self },
            Tonicized::AtResolution(_) => KeyPlay { in_play: None, tonicized: Tonicized::No, ..self },
        }
    }

    /// Returns the keys in play once a cadence confirms the key in play: the key before is dropped, unless the
    /// trial of decision 7's alternative keeps it until the key in play's span ends.
    fn confirmed(self) -> KeyPlay {
        match (self.in_play, is_on(Alternative::KeepKeyBefore)) {
            (Some(local), false) => KeyPlay {
                established: local,
                in_play: None,
                cadence_open: false,
                tonicized: Tonicized::No,
                ..self
            },
            _ => KeyPlay { cadence_open: false, ..self },
        }
    }

    /// Reports whether the key's tonic is the tonic of a key in play.
    pub fn holds(&self, key: Key) -> bool {
        self.established.tonic == key.tonic || self.in_play.is_some_and(|local| local.tonic == key.tonic)
    }
}

/// Reports whether the key is the relative major of the minor key held, which its dominant and tonic bring in as a
/// key in play, not as a tonicized chord (decision 8).
fn is_relative_major(key: Key, held: Key) -> bool {
    held.mode == Mode::Minor && key == Key::new(held.tonic - 3, Mode::Major)
}

/// Returns the slice the segment has reached: the last slice that begins within it.
fn slice_reached(segment: &KeySegment, slices: &[Slice]) -> usize {
    let start = segment.heard.start as usize;
    let Some(first) = slices.get(start) else { return start };
    let end = first.start + segment.heard.duration;
    let reached = slices[start..].partition_point(|slice| slice.start < end - 1e-6);
    start + reached.saturating_sub(1)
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
