//! The keys in which a common chord is heard as part of an extended tonicization, whether or not the music goes on to a key
//! area there (docs/design/listener-state.md, "Pivot chords and where the change is placed", decision 6).
//!
//! Key changes that lead to no cadence "nonetheless involve multiple harmonies that lead toward a goal chord. These may include
//! chords other than applied dominants, including Subdominant harmonies that relate to the goal chord", and such chords "may be
//! labeled in relation to the tonicized key" (Burstein and Straus 2016, p. 386). So a chord of the key held is heard in the
//! tonicized key too in two places:
//! - **After the tonic:** the key's tonic was heard after its sign, and nothing since has told the key established from it
//!   (`KeysKept`).
//! - **Before the sign:** it leads into the chord at which the music turns to the key, and the key's tonic follows
//!   (`Futures::keys_led_into`). "A likely candidate is the chord just before the first dominant in the new key" (Aldwell,
//!   Schachter and Cadwallader 2019, p. 250).
//!
//! The key must be a key area somewhere on the way of the music (`Futures::areas_through`, `KeysKept::areas_before`). This is our
//! inference: a key that is only ever an applied chord's goal is named well enough by the applied chord.

use super::futures::Futures;
use super::key_to_come::{Keys, begins_chord, other_key};
use crate::engine::fast_hash::FastHashSet;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::offer::common_chord::Pivot;
use crate::offers::told::histories_before;
use crate::pitch::Tpc;
use crate::rules::chord::nonchord_tone::NoteLine;
use crate::rules::key::sign::tells_old_key;
use crate::score::slicing::SliceNote;
use crate::theory::chord::{Chord, Quality};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;

/// The keys of an extended tonicization that each stored hypothesis is still in. They depend on nothing heard after it.
pub struct KeysKept(Vec<Kept>);

#[derive(Clone, Copy, Default)]
struct Kept {
    /// The keys heard in play, from which nothing has told the key established since.
    in_play: Keys,
    /// Those whose tonic was heard meanwhile.
    with_tonic: Keys,
    /// Every key that a history that came to the hypothesis held as a key area.
    areas: Keys,
}

impl KeysKept {
    /// Finds them for every hypothesis stored in the music heard.
    pub fn of(heard: &Heard) -> KeysKept {
        let mut found: Vec<Kept> = Vec::new();
        for at in 0..heard.slices().len() {
            for id in found.len() as u32..heard.first_stored_after(at) {
                let hypothesis = KeyHypothesisId::new(id);
                let before = histories_before(heard, hypothesis).filter(|&h| h != KeyHypothesisId::NONE);
                let before = before.map(|h| found[h.0 as usize]).fold(Kept::default(), Kept::with);
                found.push(before.after(heard, (hypothesis, at)));
            }
        }
        KeysKept(found)
    }

    /// The keys in which the chord of a hypothesis is still part of an extended tonicization, after their tonic.
    pub fn after_tonic(&self, hypothesis: KeyHypothesisId) -> Keys {
        self.0[hypothesis.0 as usize].with_tonic
    }

    /// The keys that a history that came to a hypothesis held as a key area.
    pub fn areas_before(&self, hypothesis: KeyHypothesisId) -> Keys {
        self.0[hypothesis.0 as usize].areas
    }
}

impl Kept {
    fn with(self, other: Kept) -> Kept {
        Kept {
            in_play: self.in_play.with(other.in_play),
            with_tonic: self.with_tonic.with(other.with_tonic),
            areas: self.areas.with(other.areas),
        }
    }

    fn after(self, heard: &Heard, (hypothesis, at): (KeyHypothesisId, usize)) -> Kept {
        let goes_on =
            |key| goes_on_in(heard, (hypothesis, at), key) || is_applied_in(heard, (hypothesis, at), key);
        let in_play = self.in_play.with(Keys::in_play(heard, hypothesis)).filter(goes_on);
        let chord = heard.segment(hypothesis).heard.chord;
        Kept {
            in_play,
            with_tonic: self.with_tonic.filter(goes_on).with(in_play.filter(|key| is_tonic(chord, key))),
            areas: self.areas.with(Keys::areas_of(heard, hypothesis)),
        }
    }
}

/// Whether the music goes on in a key at a hypothesis stored at a slice: it holds the key in play, or its chord belongs to the key
/// and no note tells the key established from it.
pub(super) fn goes_on_in(heard: &Heard, (hypothesis, at): (KeyHypothesisId, usize), key: Key) -> bool {
    let play = heard.keys_in_play(hypothesis).map(|keys| keys.play);
    let established = play.filter(|play| !play.opening).map(|play| play.established);
    let tells = |old| tells_old_key((old, key), (heard.slices(), at));
    Keys::in_play(heard, hypothesis).holds(key)
        || is_diatonic(heard.segment(hypothesis).heard.chord, key) && !established.is_some_and(tells)
}

/// Whether the music goes on in a key at a hypothesis on a chord applied to another chord of the key: "V/V in the new key" is
/// among the signs of a modulation (Kostka, Payne and Almén 2023, p. 299), not of the end of one. A chord applied to the tonic of
/// the key established is none, since the seventh of that key's own dominant marks a return to it (Caplin 2024, p. 121).
/// A note struck that is foreign to the key must belong to the chord, as "the A♯s belong to an F♯ major triad", or be a chromatic
/// passing or neighbor tone (Kostka, Payne and Almén 2023, p. 256).
pub(super) fn is_applied_in(heard: &Heard, (hypothesis, at): (KeyHypothesisId, usize), key: Key) -> bool {
    let play = heard.keys_in_play(hypothesis).map(|keys| keys.play).filter(|play| !play.opening);
    let chord = heard.segment(hypothesis).heard.chord;
    let slices = heard.slices();
    let mut struck = slices[at].notes.iter().filter(|note| note.attacked);
    let belongs = |note: &SliceNote| {
        key.is_scale_tone(note.tpc)
            || chord.member_index(note.tpc).is_some()
            || NoteLine::until_it_moves(slices, at, note).0.is_chromatic_tone()
    };
    is_applied_within(chord, (play.map(|play| play.established), key)) && struck.all(belongs)
}

fn is_applied_within(chord: Chord, (established, key): (Option<Key>, Key)) -> bool {
    let Some(goal) = goal_of(chord) else { return false };
    let is_return = established.is_some_and(|old| old.tonic == goal);
    let is_chord_of_key = |quality| is_diatonic(Chord::new(goal, quality), key);
    !is_return && goal != key.tonic && [Quality::Major, Quality::Minor].into_iter().any(is_chord_of_key)
}

/// The root of the chord to which a chord leads as its dominant or leading-tone chord, if it is one.
fn goal_of(chord: Chord) -> Option<Tpc> {
    use Quality::{Diminished, DiminishedSeventh, DominantSeventh, HalfDiminishedSeventh, Major};
    match chord.quality {
        Major | DominantSeventh => Some(chord.root - 1),
        Diminished | HalfDiminishedSeventh | DiminishedSeventh => Some(chord.root - 5),
        _ => None,
    }
}

/// Whether the chord is the key's tonic triad.
pub(super) fn is_tonic(chord: Chord, key: Key) -> bool {
    chord.root == key.tonic
        && matches!(chord.quality, Quality::Major | Quality::Minor)
        && is_diatonic(chord, key)
}

/// Whether a chord of the key leads into its dominant or is its tonic: "Among the most effective pivot chords are those that would
/// normally lead into the V chord of the new key—ii and IV" (Aldwell, Schachter and Cadwallader 2019, p. 250), and "any
/// progression that expands a tonic can be used to tonicize" (p. 490).
fn leads_to_dominant(chord: Chord, key: Key) -> bool {
    let triad = chord.quality.triad().unwrap_or(chord.quality);
    match chord.root - key.tonic {
        0 | -1 => true,
        2 => matches!(triad, Quality::Minor | Quality::Diminished),
        _ => false,
    }
}

/// Whether a chord of the key has a Tonic, Subdominant or Dominant function there (Burstein and Straus 2016, pp. 152, 211): the
/// chords on the third and sixth degrees, and the minor dominant and subtonic of a minor key, function no "more naturally in the
/// second key than in the first one" (Kostka, Payne and Almén 2023, p. 304).
/// That these are the ones left out is our inference.
fn has_function(chord: Chord, key: Key) -> bool {
    let triad = chord.quality.triad().unwrap_or(chord.quality);
    let is_dominant =
        matches!((chord.root - key.tonic, triad), (1, Quality::Major) | (5, Quality::Diminished));
    is_dominant || leads_to_dominant(chord, key)
}

impl Futures {
    /// Returns the keys other than `key` in which the chord of a hypothesis, heard in `key`, is part of an extended tonicization,
    /// with whether it leads into the key's sign or follows its tonic.
    pub fn keys_tonicized_around(
        &self,
        heard: &Heard,
        (hypothesis, key): (KeyHypothesisId, Key),
    ) -> Vec<(Key, Pivot)> {
        let chord = heard.segment(hypothesis).heard.chord;
        let kept = heard.shared_pools().keys_kept(heard);
        let areas = kept.areas_before(hypothesis).with(self.areas_through(hypothesis));
        let after = kept.after_tonic(hypothesis).filter(|other| has_function(chord, other));
        let before =
            self.keys_led_into(heard, (hypothesis, key)).filter(|other| leads_to_dominant(chord, other));
        let before = before.keys().map(|other| (other, Pivot::BeforeSign));
        let after = after.keys().map(|other| (other, Pivot::AfterTonic));
        before.chain(after).filter(|&(other, _)| other != key && areas.holds(other)).collect()
    }

    /// Returns the keys to which the music turns at the chord after that of a hypothesis heard in `key`, and whose tonic follows
    /// while the music goes on in them, where no note struck at the hypothesis tells `key` from them.
    fn keys_led_into(&self, heard: &Heard, (hypothesis, key): (KeyHypothesisId, Key)) -> Keys {
        let mut found = Keys::default();
        let mut seen = FastHashSet::default();
        let mut waiting = vec![hypothesis];
        while let Some(at) = waiting.pop() {
            for (next, link) in self.next_of(at) {
                let segment = heard.segment(next);
                if !begins_chord(heard, (at, &segment, link)) {
                    if seen.insert(next) {
                        waiting.push(next);
                    }
                } else if let Some(other) = other_key(&segment, key)
                    && self.tonics_to_come(next).holds(other)
                {
                    found = found.with(Keys::of(other));
                }
            }
        }
        let slice = self.slice_of(heard, hypothesis);
        found.filter(|other| !tells_old_key((key, other), (heard.slices(), slice)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;

    fn is_applied_within_g(root: &str) -> bool {
        let major = |tonic| Key::parse(tonic, "major").unwrap();
        let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::DominantSeventh);
        is_applied_within(chord, (Some(major("C")), major("G")))
    }

    /// B7 is V7/vi in G, as "V/V in the new key" is a sign of it (Kostka, Payne and Almén 2023, p. 299).
    #[test]
    fn a_chord_applied_to_a_chord_of_the_key_goes_on_in_it() {
        assert!(is_applied_within_g("B"));
    }

    /// G7 is V7/IV in G, but its seventh marks the return to C (Caplin 2024, p. 121).
    #[test]
    fn the_dominant_of_the_key_established_does_not() {
        assert!(!is_applied_within_g("G"));
    }
}
