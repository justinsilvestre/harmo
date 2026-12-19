//! What a listener holds of a chord besides its members and bass, for the search
//! (docs/design/listener-state.md, "Chords"): the notes outside the chord whose kind their leaving has not yet
//! shown, and a change of chord in play over a bass that may yet show it to be an embellishing chord.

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
    /// Whether the chord was not heard at the segment's last slice: no chord fitted the notes there after the
    /// history, which holds its key through the slice with the chord carried unheard (`listener::key_held`).
    pub unheard: bool,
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
    /// Whether it is a pedal point above the bass that has not yet ended in agreement with a chord
    /// (`listener_upper_pedal`).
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
    /// The bass under the other chord, as a MIDI number.
    pub bass: i32,
    /// Whether the other chord sounded from the chord's first slice, so that the chord has not yet been heard
    /// without it.
    pub from_start: bool,
    /// The pitch classes of the members of the other chord, and of any chord the notes have stated since while
    /// the change is in play, as a set of bits.
    pub other: u16,
    /// With `listener_change_outlasts`, the slice where a passing or neighbor chord came into play over a bass
    /// struck at a new pitch, by step; otherwise zero.
    pub passing_since: u32,
    /// With `listener_pedal_root`, whether the bass was held where the other chord came into play, so that the
    /// chord is kept over it as over a pedal; otherwise false.
    pub over_pedal: bool,
    /// With `listener_change_unsettled`, the direction of the step by which the bass came to the other chord, up
    /// (1) or down (-1); zero where it was held or the change came at the chord's first slice.
    pub step: i8,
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
