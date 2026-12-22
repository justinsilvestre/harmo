//! What a listener holds of a chord besides its members and bass, for the search
//! (docs/design/listener-state.md, "Chords"): the notes outside the chord whose kind their leaving has not yet
//! shown, and a change of chord in play over a bass that may yet show it to be an embellishing chord.

use crate::pitch::{Tpc, pitch_class};
use crate::theory::chord::Chord;

/// The most notes outside the chord held at once whose kind is not yet shown.
pub const UNRESOLVED: usize = 4;

/// The part of a chord segment that the listener state's chord conditions read and keep up to date.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChordListening {
    /// The notes outside the chord whose kind is not yet shown, in the order they began, each packed by
    /// `Unresolved::pack`; zero marks an empty place.
    pub unresolved: [u32; UNRESOLVED],
    /// Another chord stated by the notes over a bass approached by step or held, while the chord goes on.
    pub change: Option<ChangeInPlay>,
}

/// A note outside the chord whose kind its leaving has not yet shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unresolved {
    /// The slice where the note began, and its place among that slice's notes.
    pub onset: usize,
    pub note: usize,
    /// Whether the note was held into the chord from before the chord began.
    pub held_into_chord: bool,
    /// Whether it is taken as a free anticipation, approached and left by leap, which only the next chord
    /// can answer.
    pub awaits_next_chord: bool,
    /// Whether it is a held bass pedal point that has not yet ended in agreement with a chord.
    pub pedal: bool,
}

impl Unresolved {
    pub fn pack(self) -> u32 {
        let flags = u32::from(self.held_into_chord)
            | u32::from(self.awaits_next_chord) << 1
            | u32::from(self.pedal) << 2;
        (self.onset as u32 + 1) << 9 | (self.note as u32 & 0x3f) << 3 | flags
    }

    pub fn unpack(packed: u32) -> Option<Unresolved> {
        (packed != 0).then(|| Unresolved {
            onset: (packed >> 9) as usize - 1,
            note: (packed >> 3 & 0x3f) as usize,
            held_into_chord: packed & 1 != 0,
            awaits_next_chord: packed & 2 != 0,
            pedal: packed & 4 != 0,
        })
    }
}

/// A chord stated by the notes while the chord before goes on over a bass that moved to it by step, or held:
/// a passing or neighbor chord, or chords over a pedal point, until the bass or the return of the chord shows
/// which (Burstein and Straus 2016, p. 330; Kostka, Payne and Almén 2023, pp. 137, 210). Or a chord stated by
/// the notes at a chord's first slice, whose notes outside it delay the chord's arrival over its bass, as a
/// cadential six-four delays the dominant's (Burstein and Straus 2016, p. 285; KPA p. 135).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChangeInPlay {
    /// The bass under the other chord, as a MIDI number: the last struck, where it has moved among the members of the
    /// chord that goes on.
    pub bass: i32,
    /// Whether the other chord sounded from the chord's first slice, so that the chord has not yet been heard
    /// without it.
    pub from_start: bool,
    /// The pitch classes of the members of the other chord, and of any chord the notes have stated since while
    /// the change is in play, as a set of bits.
    pub other: u16,
    /// Whether the chord that goes on sounded whole just before the other chord entered (`change::is_stated_before`),
    /// so that the other chord may lie between two statements of it.
    pub stated: bool,
}

impl ChangeInPlay {
    /// Reports whether a note of pitch `tpc`, outside the chord that goes on, `chord`, belongs to a passing or neighbor
    /// chord that the notes state over it, or to a chord over its pedal point. Such a chord is "created by tones that
    /// embellish an underlying harmony" (Burstein and Straus 2016, p. 338), and "any of the remaining chordal tones can
    /// appear in the soprano" over the neighbor tone in its bass (Aldwell, Schachter and Cadwallader 2019, p. 149). So
    /// its tones may leap among themselves, as those of any chord do (B&S p. 125): the return of the chord before shows
    /// that they embellish it, not the kind of nonchord tone each makes in its own line.
    ///
    /// Such a chord lies between two statements of the chord it embellishes (Kostka, Payne and Almén 2023, pp. 137,
    /// 140), so the chord must have been stated before it (`stated`). The notes that delay a chord at its first slice
    /// are none, since each resolves in its own line (B&S p. 285). Nor is a single tone outside the chord that makes
    /// another triad with the chord's own members, as A does over C major: it embellishes alone, and its line shows its
    /// kind as any nonchord tone's does.
    pub fn has_as_member(self, chord: Chord, tpc: Tpc) -> bool {
        let own = chord.members().fold(0u16, |set, member| set | 1 << pitch_class(member));
        let foreign = self.other & !own;
        self.stated && !self.from_start && foreign.count_ones() > 1 && foreign & 1 << pitch_class(tpc) != 0
    }
}

impl ChordListening {
    /// Returns the notes whose kind is not yet shown.
    pub fn unresolved(&self) -> impl Iterator<Item = Unresolved> + '_ {
        self.unresolved.iter().filter_map(|&packed| Unresolved::unpack(packed))
    }

    /// Returns the listening with the given notes whose kind is not yet shown, the oldest left out where they
    /// are more than it holds.
    pub fn with_unresolved(self, notes: &[Unresolved]) -> ChordListening {
        let mut unresolved = [0; UNRESOLVED];
        let kept = &notes[notes.len().saturating_sub(UNRESOLVED)..];
        for (place, note) in unresolved.iter_mut().zip(kept) {
            *place = note.pack();
        }
        ChordListening { unresolved, ..self }
    }
}
