//! What the notes show of a key that the music has left behind after a cadence in another (docs/design/listener-state.md,
//! "A key left behind"). All of it is read from the notes, and a tonic stands for both its modes.

use crate::engine::model::Category;
use crate::pitch::Tpc;
use crate::rules::chord::sounding::state;
use crate::rules::function::vocabulary::interpret;
use crate::score::slicing::SliceNote;
use crate::theory::chord::{Chord, QUALITIES, Quality};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};

/// The notes sounding at a moment, with the triads and seventh chords that they state. Notes that leave a chord open, such as
/// a third alone, state each chord they may be.
#[derive(Clone, Debug)]
pub struct ChordsStated<'a> {
    notes: &'a [SliceNote],
    bass: Option<Tpc>,
    chords: Vec<Chord>,
}

impl ChordsStated<'_> {
    pub fn by(notes: &[SliceNote]) -> ChordsStated<'_> {
        let mut roots: Vec<Tpc> = notes.iter().map(|note| note.tpc).collect();
        roots.sort_unstable();
        roots.dedup();
        let is_spelled =
            |chord: Chord| notes.iter().all(|note| chord.members().any(|member| member == note.tpc));
        let on = |root: Tpc| QUALITIES.iter().map(move |&quality| Chord::new(root, quality));
        let is_plain = |chord: &Chord| {
            !matches!(chord.quality, Quality::ItalianSixth | Quality::FrenchSixth | Quality::GermanSixth)
        };
        let chords = roots.into_iter().flat_map(on).filter(is_plain);
        let chords = chords.filter(|&chord| is_spelled(chord) && state(notes, chord)).collect();
        let bass = notes.iter().min_by_key(|note| note.midi).map(|note| note.tpc);
        ChordsStated { notes, bass, chords }
    }

    pub fn is_none(&self) -> bool {
        self.chords.is_empty()
    }

    /// Whether one of them is the tonic triad, in either mode.
    pub fn have_tonic(&self, tonic: Tpc) -> bool {
        self.tonic_triad(tonic).is_some()
    }

    /// The tonic triad among them, in either mode.
    pub fn tonic_triad(&self, tonic: Tpc) -> Option<Chord> {
        self.chords.iter().copied().find(|&chord| is_tonic_triad(chord, tonic))
    }

    /// Whether all of them are the tonic triad, in either mode.
    pub fn are_tonic(&self, tonic: Tpc) -> bool {
        self.chords.iter().all(|&chord| is_tonic_triad(chord, tonic))
    }

    /// Whether one of them leads to the tonic as its dominant or leading-tone chord.
    pub fn lead_to(&self, tonic: Tpc) -> bool {
        self.have_dominant_seventh(tonic) || self.chords.contains(&dominant_triad(tonic))
    }

    /// Whether one of them is the dominant seventh or a leading-tone chord of the tonic. V7 "has so strong a drive toward I
    /// that the listener is prepared for the return of the tonic" (Aldwell, Schachter and Cadwallader 2019, p. 252).
    fn have_dominant_seventh(&self, tonic: Tpc) -> bool {
        self.dominant_seventh(tonic).is_some()
    }

    /// That chord.
    fn dominant_seventh(&self, tonic: Tpc) -> Option<Chord> {
        self.chords.iter().copied().find(|chord| match chord.quality {
            Quality::DominantSeventh => chord.root == tonic + 1,
            Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
                chord.root == tonic + 5
            }
            _ => false,
        })
    }

    /// Whether they show the key on `tonic` again after the music has gone on in `other`, as the chords just before, which
    /// led to the tonic where `was_led_to` is set, let them:
    /// - its dominant seventh or a leading-tone chord, or its dominant triad with a leading tone that `other` lacks. The
    ///   dominant seventh is the best way to make the return clear (Aldwell, Schachter and Cadwallader 2019, p. 252);
    /// - its augmented sixth, which "is frequently used just after a modulation to make it clear to the listener that a
    ///   modulation has, in fact, occurred" (Kostka, Payne and Almén 2023, p. 383);
    /// - its tonic after its dominant, or in root position where `other` lacks that chord, since the composer "can simply
    ///   introduce the I chord in a place of some prominence" (Aldwell, Schachter and Cadwallader 2019, p. 252).
    pub fn show_again(&self, tonic: Tpc, other: Key, was_led_to: bool) -> bool {
        let is_foreign_tonic =
            |&chord: &Chord| is_tonic_triad(chord, tonic) && self.sounds_outside(chord, other);
        let stands_alone = || self.bass == Some(tonic) && self.chords.iter().any(is_foreign_tonic);
        let leading_tone = tonic + 5;
        let has_own_dominant = || {
            self.chords.contains(&dominant_triad(tonic))
                && self.sounds(leading_tone)
                && !other.is_scale_tone(leading_tone)
        };
        self.have_dominant_seventh(tonic)
            || has_own_dominant()
            || self.are_augmented_sixth(tonic)
            || self.have_tonic(tonic) && (was_led_to || stands_alone())
    }

    /// Whether the notes are an augmented sixth chord of the key on `tonic`: the lowered sixth and raised fourth degrees with
    /// the tonic, and the third or the second degree or neither.
    fn are_augmented_sixth(&self, tonic: Tpc) -> bool {
        let (sixth, fourth, third, second) = (tonic - 4, tonic + 6, tonic - 3, tonic + 2);
        let members = [sixth, tonic, fourth, third, second];
        [sixth, tonic, fourth].into_iter().all(|member| self.sounds(member))
            && self.notes.iter().all(|note| members.contains(&note.tpc))
    }

    /// Whether one of them is the dominant of `other` and tells it from the key on `tonic`: its dominant seventh or
    /// leading-tone chord, or its dominant triad where the key on `tonic` lacks it.
    pub fn approach(&self, other: Key, tonic: Tpc) -> bool {
        self.approaching(other, tonic).is_some()
    }

    /// The chord that does.
    pub fn approaching(&self, other: Key, tonic: Tpc) -> Option<Chord> {
        let triad = dominant_triad(other.tonic);
        let tells = self.chords.contains(&triad) && !is_in_key_on(triad, tonic);
        self.dominant_seventh(other.tonic).or(tells.then_some(triad))
    }

    /// Whether no key on `tonic` has any of them, even as an applied chord.
    pub fn contradict(&self, tonic: Tpc) -> bool {
        let has = |&chord: &Chord| is_in_key_on(chord, tonic) || is_applied(chord, tonic);
        !self.is_none() && !self.chords.iter().any(has)
    }

    /// Whether a member of the chord outside the key's scale sounds.
    fn sounds_outside(&self, chord: Chord, key: Key) -> bool {
        chord.members().any(|member| !key.is_scale_tone(member) && self.sounds(member))
    }

    fn sounds(&self, note: Tpc) -> bool {
        self.notes.iter().any(|sounding| sounding.tpc == note)
    }
}

fn modes(tonic: Tpc) -> [Key; 2] {
    [Key::new(tonic, Mode::Major), Key::new(tonic, Mode::Minor)]
}

fn is_in_key_on(chord: Chord, tonic: Tpc) -> bool {
    modes(tonic).iter().any(|&key| is_diatonic(chord, key))
}

fn is_applied(chord: Chord, tonic: Tpc) -> bool {
    let is_applied_in =
        |&key: &Key| interpret(key, chord).iter().any(|function| function.category == Category::Applied);
    modes(tonic).iter().any(is_applied_in)
}

fn is_tonic_triad(chord: Chord, tonic: Tpc) -> bool {
    chord.root == tonic && matches!(chord.quality, Quality::Major | Quality::Minor)
}

fn dominant_triad(tonic: Tpc) -> Chord {
    Chord::new(tonic + 1, Quality::Major)
}
