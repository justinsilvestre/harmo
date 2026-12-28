//! What the events of a slice do to the keys of a listener who holds one local tonic possible, or none.

use super::change::{Change, Changes, Leaves, NoEnd, SettledBy};
use super::{KeyPlay, Tonicized, heard_of};
use crate::engine::model::KeySegment;
use crate::rules::key::group_boundary::begins_group;
use crate::rules::key::in_play::{
    Heard, Lead, Sign, Signed, cadence, goes_on_in, is_local_tonic, is_own_chord, is_tonic_triad, lead_of,
    picardy_over, settle_mode, sign_of_new_key, triad_mode,
};
use crate::rules::key::opening::{holds_notes_so_far, states_tonic};
use crate::rules::key::sign::accidental_ahead;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::{Key, Mode};

/// The keys in play for a listener who holds one local tonic possible, or none: what the events of
/// `rules::key::in_play` read. Its keys change only by a `Change` (`made`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct One {
    /// The key established, or the opening reading while `opening` holds.
    established: Key,
    /// Another key in play as a local tonic, unconfirmed.
    in_play: Option<Key>,
    /// Whether the key established is still an opening reading that no sign has settled.
    opening: bool,
    /// Whether a cadence in the key in play has arrived and whether it ends a group is not yet heard: the
    /// question of "I–V–I as a cadence or a prolonged tonic" held open (docs/design/listener-state.md,
    /// decision 15), with the key established still held as the key a return goes back to.
    cadence_open: bool,
    /// What the chord heard last leads to as a dominant. It follows from the chord, so it keeps no two
    /// listeners apart who hear the same chord.
    lead: Option<Lead>,
    /// Where an applied chord brought the key in play in, how far the music has gone past it.
    tonicized: Tonicized,
}

impl One {
    /// Each possibility that the keys in play hold.
    pub(super) fn each_of(play: &KeyPlay) -> impl Iterator<Item = One> + use<> {
        let (established, opening, cadence_open, lead) =
            (play.established, play.opening, play.cadence_open, play.lead);
        let one =
            move |(in_play, tonicized)| One { established, in_play, opening, cadence_open, lead, tonicized };
        play.locals.each().map(one)
    }

    pub fn established(&self) -> Key {
        self.established
    }

    /// The local tonic, with how far the music has gone past the applied chord that brought it in.
    pub fn local(&self) -> Option<(Key, Tonicized)> {
        self.in_play.map(|key| (key, self.tonicized))
    }

    pub fn is_opening(&self) -> bool {
        self.opening
    }

    pub fn is_cadence_open(&self) -> bool {
        self.cadence_open
    }

    pub(super) fn lead(&self) -> Option<Lead> {
        self.lead
    }

    /// Makes a change, telling it to `changes`: the only way in which a listener's keys change.
    fn made(self, change: Change, changes: &mut impl Changes) -> One {
        changes.made(change);
        self.with(change)
    }

    fn with(self, change: Change) -> One {
        let no_local = One { in_play: None, cadence_open: false, tonicized: Tonicized::No, ..self };
        match change {
            Change::ComesIn { key, by, .. } => {
                One { in_play: Some(key), tonicized: self.stage_after(key, by.sign()), ..no_local }
            }
            Change::GoesOnToDominant { .. } => One { tonicized: Tonicized::AtApplied, ..self },
            Change::Settled { key, by: SettledBy::CadenceInLocal(_) } => {
                One { established: key, opening: false, ..no_local }
            }
            Change::Settled { .. } => One { opening: false, ..self },
            Change::CadenceArrives { .. } => One { cadence_open: true, ..self },
            Change::Confirmed { key, .. } => One { established: key, ..no_local },
            Change::CadenceEndsNothing { .. } => One { cadence_open: false, ..self },
            Change::GoesPastSign(stage) => One { tonicized: stage, ..self },
            Change::Leaves { .. } => no_local,
            Change::TurnsMode { to } => One { in_play: Some(to), ..self },
        }
    }

    /// How far the music has gone past the sign that brings a key in, as it does.
    fn stage_after(&self, key: Key, sign: Sign) -> Tonicized {
        match sign {
            Sign::Applied | Sign::AugmentedSixth | Sign::Return => Tonicized::AtApplied,
            Sign::TonicSixFour => Tonicized::AtSixFour,
            Sign::TonicAfterDominant if !is_relative_major(key, self.established) => Tonicized::AtResolution,
            Sign::Subtonic => Tonicized::AtResolution,
            Sign::TonicAfterDominant | Sign::Direct => Tonicized::No,
        }
    }

    /// Returns the local tonic held before the chord, in major, where the chord has turned it to minor. A minor tonic triad
    /// in a major key may be a chord borrowed from the minor mode or a sign that the minor mode takes over: "the term
    /// change of mode, or mode mixture, is used", and no modulation takes place (Kostka, Payne and Almén 2023, pp. 300,
    /// 362). Which it is stays open, as it does in a key established, which names chords in both modes
    /// (`rules::key::mode`).
    pub(super) fn kept_major(&self, before: Option<Key>) -> Option<(Key, Tonicized)> {
        let (before, now) = (before?, self.in_play?);
        let has_turned = before == Key::new(now.tonic, Mode::Major) && now.mode == Mode::Minor;
        has_turned.then_some((before, self.tonicized))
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
    ///
    /// The events are tested at the slice heard now, with the members of the chord heard so far: where the chord
    /// began is no part of the state (docs/design/listener-state.md, "What a state needs to hold"), so two
    /// listeners who hold the same state hear the next slice alike.
    pub(super) fn after(self, segment: &KeySegment, slices: &[Slice], changes: &mut impl Changes) -> One {
        let heard = heard_of(segment, slices);
        let Heard { chord, bass, members, index: at, .. } = heard;
        let start = segment.heard.start as usize;
        let before = self.settle(slices, at, start, changes).past_applied(at == start, chord, changes);
        let (held, local) = (before.established, before.in_play);
        let mut play = One { lead: lead_of(chord, bass, members), ..before };
        if before.opening
            && let Some(lead) = settling(before.lead, &heard, held)
        {
            let by = SettledBy::TonicAfterDominant(lead);
            play = play.made(Change::Settled { key: held, by }, changes);
        }
        let own_tonic = local.is_some_and(|local| is_local_tonic(&heard, local));
        // The key on a minor key's lowered seventh is a sign against a minor key heard as a key; an opening reading
        // is only a scale that holds the notes, both forms of its sixth and seventh degrees among them.
        let opening_subtonic = |by: &Signed| before.opening && by.sign() == Sign::Subtonic;
        let sign = sign_of_new_key(held, local, before.lead, &heard)
            .filter(|(_, by)| !own_tonic && !opening_subtonic(by));
        play = match (sign, local) {
            (Some((goal, Signed::Applied(_))), Some(local)) if keeps_dominant_key(held, local, goal) => {
                play.made(Change::GoesOnToDominant { key: local }, changes)
            }
            (Some((key, by)), instead_of) => {
                print_augmented_sixth(by, key, (slices, start, at));
                play.made(Change::ComesIn { key, by, beside: held, instead_of }, changes)
            }
            (None, Some(local)) if !own_tonic => match goes_on_in(held, local, before.lead, &heard) {
                Some(how) => play.made(Change::Leaves { key: local, why: Leaves::GoesOn(how) }, changes),
                None => play,
            },
            (None, _) => play,
        };
        if let Some(local) = play.in_play {
            let to = picardy_over(settle_mode(local, &heard), &heard);
            let fired = Some(triad_mode(local, &heard)).filter(|&old| old != to);
            print_picardy(fired, Some(to), (slices, start, at));
            if to != local {
                play = play.made(Change::TurnsMode { to }, changes);
            }
        }
        let cadence = cadence(before.lead, &heard).filter(|&(key, _)| {
            let stated = !before.opening || states_tonic(chord, &slices[at], true);
            print_unstated(!stated, key, (slices, start, at));
            stated
        });
        let Some((key, dominant)) = cadence else { return play };
        match local.filter(|local| local.tonic == key.tonic) {
            Some(local) if before.opening => {
                print_settled_on_local((held, local), (slices, start, at));
                let by = SettledBy::CadenceInLocal(dominant);
                play.made(Change::Settled { key: settle_mode(local, &heard), by }, changes)
            }
            Some(local) => play.made(
                Change::CadenceArrives { key: settle_mode(local, &heard), dominant, beside: held },
                changes,
            ),
            None if key.tonic == held.tonic && before.opening && is_ambiguous(before.lead, &heard) => {
                print_ambiguous(key, (slices, start, at));
                play
            }
            None if key.tonic == held.tonic => {
                if let Some(local) = play.in_play {
                    let why = Leaves::CadenceInHeld(dominant);
                    play = play.made(Change::Leaves { key: local, why }, changes);
                }
                if play.opening {
                    let by = SettledBy::Cadence(dominant);
                    play = play.made(Change::Settled { key: held, by }, changes);
                }
                play
            }
            None => play,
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
    pub(super) fn settle(
        self,
        slices: &[Slice],
        at: usize,
        chord_start: usize,
        changes: &mut impl Changes,
    ) -> One {
        let Some(key) = self.in_play.filter(|_| self.cadence_open) else { return self };
        if begins_group(slices, at) {
            return match accidental_ahead(key, self.established, slices, at) {
                Some(note) => {
                    let why = NoEnd::ReturnsToHeld(note);
                    self.made(Change::CadenceEndsNothing { key, why }, changes)
                }
                None => self.made(Change::Confirmed { key, instead_of: self.established }, changes),
            };
        }
        match at == chord_start {
            true => self.made(Change::CadenceEndsNothing { key, why: NoEnd::NoGroupBegins }, changes),
            false => self,
        }
    }

    /// Returns the keys in play as `chord` begins, where `begins`, after an applied chord: the chord after it is its
    /// resolution, and the local tonic it brought in goes on past that while the chords that begin are its own
    /// (`rules::key::in_play::is_own_chord`). At a chord that is not, it lapses, unless a cadence in it is open. After a
    /// tonic six-four the chord after it is the dominant it delays, heard as the applied chord. A further sign of the key
    /// brings it in again (`rules::key::in_play`).
    fn past_applied(self, begins: bool, chord: Chord, changes: &mut impl Changes) -> One {
        let Some(local) = self.in_play.filter(|_| begins && !self.cadence_open) else { return self };
        match self.tonicized {
            Tonicized::No => self,
            Tonicized::AtSixFour => self.made(Change::GoesPastSign(Tonicized::AtApplied), changes),
            Tonicized::AtApplied => self.made(Change::GoesPastSign(Tonicized::AtResolution), changes),
            Tonicized::AtResolution if is_own_chord(chord, local) => self,
            Tonicized::AtResolution => {
                self.made(Change::Leaves { key: local, why: Leaves::AtForeignChord }, changes)
            }
        }
    }
}

/// Prints where a minor key in play is kept minor at its major tonic triad, or turned major after it
/// (`rules::key::in_play::picardy_over`), against the mode its tonic triad alone would settle: both keys, the one
/// the alternative holds and the one held now (`engine::search::listener::fires`).
fn print_picardy(old: Option<Key>, now: Option<Key>, (slices, start, at): (&[Slice], usize, usize)) {
    use crate::engine::search::listener::fires;
    let (Some(old), Some(now)) = (old, now) else { return };
    if fires::is_on() {
        let (start, at) = (slices[start].start, slices[at].start);
        fires::print("picardy", start, at, Some(old));
        fires::print("picardy", start, at, Some(now));
    }
}

/// Prints where an augmented sixth chord brings a key in (`engine::search::listener::fires`).
fn print_augmented_sixth(by: Signed, key: Key, (slices, start, at): (&[Slice], usize, usize)) {
    use crate::engine::search::listener::fires;
    if matches!(by, Signed::AugmentedSixth(_)) && fires::is_on() {
        fires::print("aug_sixth", slices[start].start, slices[at].start, Some(key));
    }
}

/// Reports whether the key in play is the dominant's key of the key held and an applied chord's goal is its
/// dominant: "a cadential I64–V or V/V in the new key" is among the signs of a modulation (Kostka, Payne and
/// Almén 2023, p. 299), so V/V in the dominant's key keeps that key in play, not only its dominant chord.
fn keeps_dominant_key(held: Key, local: Key, goal: Key) -> bool {
    local.tonic == held.tonic + 1 && goal.tonic == local.tonic + 1
}

/// Reports whether the key is the relative major of the minor key held, which its dominant and tonic bring in as a
/// key in play, not as a tonicized chord (decision 8).
fn is_relative_major(key: Key, held: Key) -> bool {
    held.mode == Mode::Minor && key == Key::new(held.tonic - 3, Mode::Major)
}

/// Returns the dominant after which the chord settles the opening reading on `key`: its tonic triad after a dominant of it, where
/// the dominant is not a major triad whose own key's scale holds every note so far. A C major arpeggio "clearly
/// implies C major, yet all of these pitches are also present in G major and F major" (Temperley 2001, p. 182),
/// and a tonic followed by its subdominant is no sign of the subdominant's key, so G then C settles neither G nor C
/// while both scales hold the notes.
fn settling(lead: Option<Lead>, heard: &Heard, key: Key) -> Option<Lead> {
    let lead = lead.filter(|lead| lead.goal == key.tonic)?;
    let sign = is_tonic_triad(heard, key) && !is_ambiguous(Some(lead), heard);
    let stated = states_tonic(heard.chord, &heard.slices[heard.index], false);
    print_unstated(sign && !stated, key, (heard.slices, heard.index, heard.index));
    (sign && stated).then_some(lead)
}

/// Whether the dominant `lead` names is a major triad whose own key's scale holds the notes so far, so that its
/// going to the tonic is as well heard as a tonic going to its subdominant: of a C major arpeggio, "also present in G
/// major and F major", the notes give "no basis for choosing between them" (Temperley 2001, p. 182). At the opening,
/// neither the tonic after it nor a cadence on it settles the opening reading.
fn is_ambiguous(lead: Option<Lead>, heard: &Heard) -> bool {
    lead.is_some_and(|lead| {
        lead.triad && holds_notes_so_far(Key::new(lead.root, Mode::Major), heard.slices, heard.index)
    })
}

/// Prints where a cadence in the opening reading's key does not settle it, its dominant ambiguous (`is_ambiguous`).
fn print_ambiguous(key: Key, (slices, start, at): (&[Slice], usize, usize)) {
    use crate::engine::search::listener::fires;
    if fires::is_on() {
        fires::print("opening_cadence_ambiguous", slices[start].start, slices[at].start, Some(key));
    }
}

/// Prints where a cadence in a local tonic settles the opening reading on that tonic, rather than on the opening
/// reading `held` it was heard beside: both keys.
fn print_settled_on_local((held, local): (Key, Key), (slices, start, at): (&[Slice], usize, usize)) {
    use crate::engine::search::listener::fires;
    if fires::is_on() {
        fires::print("opening_cadence_local", slices[start].start, slices[at].start, Some(held));
        fires::print("opening_cadence_local", slices[start].start, slices[at].start, Some(local));
    }
}

/// Prints where a sign would settle the opening reading on `key` but the notes do not state its tonic
/// (`rules::key::opening::states_tonic`).
fn print_unstated(fired: bool, key: Key, (slices, start, at): (&[Slice], usize, usize)) {
    use crate::engine::search::listener::fires;
    if fired && fires::is_on() {
        fires::print("opening_unstated", slices[start].start, slices[at].start, Some(key));
    }
}
