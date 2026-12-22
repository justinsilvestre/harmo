//! The chords heard in each segment, which `KEY_FIT` weighs beside the notes: a key is the likelier the more common in it
//! are the chords that sound.

use super::{KEYS, key_index, key_notes};
use crate::offers::added::figure::BEAT_LEVEL;
use crate::pitch::{Tpc, pitch_class};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
use std::sync::LazyLock;

/// The chords that count: the triads and seventh chords of the keys.
const QUALITIES: [Quality; 8] = [
    Quality::Major,
    Quality::Minor,
    Quality::Diminished,
    Quality::DominantSeventh,
    Quality::MinorSeventh,
    Quality::MajorSeventh,
    Quality::HalfDiminishedSeventh,
    Quality::DiminishedSeventh,
];

/// The share of the chords on each degree, I to VII, in music in a major and in a minor key: Budge's count of chords in
/// music of the eighteenth and nineteenth centuries (Krumhansl 1990, table 7.9, p. 181).
const SHARES: [[f64; 7]; 2] = [
    [0.4179, 0.0835, 0.0135, 0.0845, 0.3168, 0.0527, 0.0276],
    [0.4037, 0.0690, 0.0125, 0.1059, 0.3176, 0.0489, 0.0373],
];

/// The indices of V and VII in `SHARES`.
const DOMINANT: usize = 4;
const LEADING_TONE: usize = 6;

/// The fifths from the root of a chord's goal up to the root of its dominant, and to that of its leading-tone chord.
const DOMINANT_FIFTHS: i32 = 1;
const LEADING_TONE_FIFTHS: i32 = 5;

/// What a chord is in a key.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    /// A chord of the key, on the degree with this index in `SHARES`.
    Own {
        degree: usize,
    },
    /// The chord on V or VII (`function`) of a major or minor triad of the key, which stands on the degree `goal`.
    Applied {
        goal: usize,
        goal_mode: Mode,
        function: usize,
    },
    Foreign,
}

/// Adds the chord that sounds complete at a slice, if any, to those heard in its segment. A chord counts where the slice
/// begins on a beat, and once in a segment, a triad and its seventh chords being one chord.
pub fn hear(chords: &mut Vec<Chord>, slice: &Slice) {
    if slice.metric_level < BEAT_LEVEL {
        return;
    }
    let Some(chord) = complete_chord(slice.notes.iter().map(|note| note.tpc)) else { return };
    if !chords.iter().any(|&heard| identity(heard) == identity(chord)) {
        chords.push(chord);
    }
}

/// The logarithm of the share of the chords in the key with index `key` that are such as `chord`.
pub fn log_share(chord: Chord, key: usize) -> f64 {
    let quality =
        QUALITIES.iter().position(|&quality| quality == chord.quality).expect("a chord that counts");
    LOG_SHARES[quality][usize::from(pitch_class(chord.root))][key]
}

/// The Roman numeral, in root position, by which `chord` counts in `key`, or `None` where it is foreign to the key.
pub fn figure(chord: Chord, key: Key) -> Option<String> {
    let root = pitch_class(chord.root);
    let spelled = |pc: u8| (key.tonic - 5..=key.tonic + 6).find(|&tpc| pitch_class(tpc) == pc);
    let numeral =
        |tonicized, root| Label::new(key, tonicized, Chord::new(root, chord.quality), root).figure();
    match place(root, chord.quality, key_index(pitch_class(key.tonic), key.mode)) {
        Place::Own { .. } => Some(numeral(None, spelled(root)?)),
        Place::Applied { goal, goal_mode, function } => {
            let fifths = if function == DOMINANT { DOMINANT_FIFTHS } else { LEADING_TONE_FIFTHS };
            let goal_root = spelled(pitch_class(chord.root - fifths))?;
            let tonicized = (goal != 0).then(|| Key::new(goal_root, goal_mode));
            Some(numeral(tonicized, goal_root + fifths))
        }
        Place::Foreign => None,
    }
}

/// The chord whose members, by their spelling, are exactly the notes. No two of the chords that count are spelled alike.
fn complete_chord(notes: impl Iterator<Item = Tpc>) -> Option<Chord> {
    let mut distinct: Vec<Tpc> = Vec::with_capacity(5);
    for note in notes {
        if !distinct.contains(&note) {
            distinct.push(note);
        }
        if distinct.len() > 4 {
            return None;
        }
    }
    let chords = distinct.iter().flat_map(|&root| QUALITIES.map(|quality| Chord::new(root, quality)));
    chords
        .filter(|chord| chord.quality.template().len() == distinct.len())
        .find(|chord| chord.members().all(|member| distinct.contains(&member)))
}

/// What makes two chords one: the root and the triad.
fn identity(chord: Chord) -> (u8, Quality) {
    (pitch_class(chord.root), chord.quality.triad().unwrap_or(chord.quality))
}

/// `log_share` by the chord's quality as `QUALITIES` numbers it, the pitch class of its root and the key.
static LOG_SHARES: LazyLock<[[[f64; KEYS]; 12]; QUALITIES.len()]> = LazyLock::new(|| {
    QUALITIES.map(|quality| {
        std::array::from_fn(|root| {
            std::array::from_fn(|key| share(place(root as u8, quality, key), key % 2).ln())
        })
    })
});

/// The share of the chords in a key of the mode given, 0 for major and 1 for minor, that are in `place`: an applied chord
/// has the share of its goal times that of V or VII in a major key, and a foreign one what the shares of the key's own
/// chords leave.
fn share(place: Place, mode: usize) -> f64 {
    match place {
        Place::Own { degree } => SHARES[mode][degree],
        Place::Applied { goal, function, .. } => SHARES[mode][goal] * SHARES[0][function],
        Place::Foreign => 1.0 - SHARES[mode].iter().sum::<f64>(),
    }
}

fn place(root: u8, quality: Quality, key: usize) -> Place {
    if let Some(degree) = own_degree(root, quality, key) {
        return Place::Own { degree };
    }
    let (fifths, function) = match quality {
        Quality::Major | Quality::DominantSeventh => (DOMINANT_FIFTHS, DOMINANT),
        Quality::Diminished | Quality::HalfDiminishedSeventh | Quality::DiminishedSeventh => {
            (LEADING_TONE_FIFTHS, LEADING_TONE)
        }
        _ => return Place::Foreign,
    };
    let goal_root = pitch_class(i32::from(root) * 7 - fifths);
    [(Quality::Major, Mode::Major), (Quality::Minor, Mode::Minor)]
        .iter()
        .find_map(|&(triad, goal_mode)| Some((own_degree(goal_root, triad, key)?, goal_mode)))
        .map_or(Place::Foreign, |(goal, goal_mode)| Place::Applied { goal, goal_mode, function })
}

/// The degree, from 0, on which a chord stands in a key that holds all its notes.
fn own_degree(root: u8, quality: Quality, key: usize) -> Option<usize> {
    let mode = if key % 2 == 1 { Mode::Minor } else { Mode::Major };
    let step = |pc: u8| (usize::from(pc) + 12 - key / 2) % 12;
    let index = |pc: u8| key_notes(mode).iter().position(|&note| usize::from(note) == step(pc));
    let is_own = quality
        .template()
        .iter()
        .all(|fifths| index((i32::from(root) + 7 * fifths).rem_euclid(12) as u8).is_some());
    let root_index = index(root).filter(|_| is_own)?;
    // In minor, both forms of the sixth degree and of the seventh are among the notes.
    Some(match mode {
        Mode::Major => root_index,
        Mode::Minor => [0, 1, 2, 3, 4, 5, 5, 6, 6][root_index],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;

    fn spelled(names: &str) -> Option<Chord> {
        complete_chord(names.split(' ').map(|name| tpc_from_name(name).expect("a note name")))
    }

    fn figure_in(names: &str, tonic: &str, mode: Mode) -> Option<String> {
        figure(spelled(names).expect("a chord"), Key::new(tpc_from_name(tonic).expect("a note name"), mode))
    }

    fn share_in(names: &str, key: usize) -> f64 {
        log_share(spelled(names).expect("a chord"), key).exp()
    }

    const C_MAJOR: usize = 0;
    const C_MINOR: usize = 1;

    #[test]
    fn a_chord_sounds_complete_where_its_members_and_no_others_sound() {
        let g7 = Chord::new(1, Quality::DominantSeventh);
        assert_eq!(spelled("B D F G G"), Some(g7));
        assert_eq!(spelled("G B F"), None);
        assert_eq!(spelled("C G B D F"), None);
    }

    /// A♭, C, E♭ and F♯, an augmented sixth, sound like A♭⁷ but are not spelled as a seventh chord.
    #[test]
    fn an_augmented_sixth_is_no_seventh_chord() {
        assert_eq!(spelled("Ab C Eb F#"), None);
        assert!(spelled("Ab C Eb Gb").is_some());
    }

    #[test]
    fn no_two_chords_that_count_are_spelled_alike() {
        for quality in QUALITIES {
            let chord = Chord::new(0, quality);
            assert_eq!(complete_chord(chord.members()), Some(chord));
            let others = chord.members().flat_map(|root| QUALITIES.map(|other| Chord::new(root, other)));
            let alike = |other: &Chord| {
                other.quality.template().len() == quality.template().len()
                    && other.members().all(|member| chord.member_index(member).is_some())
            };
            assert_eq!(others.filter(alike).count(), 1);
        }
    }

    #[test]
    fn a_chord_of_the_key_has_the_share_of_its_degree() {
        assert!((share_in("G B D F", C_MAJOR) - 0.3168).abs() < 1e-12);
        assert!((share_in("Bb D F", C_MINOR) - 0.0373).abs() < 1e-12);
        assert_eq!(figure_in("G B D F", "C", Mode::Minor).as_deref(), Some("V7"));
    }

    /// A⁷ in C is the dominant of ii, and F♯, A, C and E♭ the leading-tone chord of V.
    #[test]
    fn an_applied_chord_has_the_share_of_its_goal_times_that_of_the_dominant() {
        assert!((share_in("A C# E G", C_MAJOR) - 0.0835 * 0.3168).abs() < 1e-12);
        assert!((share_in("F# A C Eb", C_MAJOR) - 0.3168 * 0.0276).abs() < 1e-12);
        assert_eq!(figure_in("A C# E G", "C", Mode::Major).as_deref(), Some("V7/ii"));
        assert_eq!(figure_in("F# A C Eb", "C", Mode::Major).as_deref(), Some("viio7/V"));
        assert_eq!(figure_in("B D F Ab", "C", Mode::Major).as_deref(), Some("viio7"));
    }

    /// F♯ major in C would be the dominant of B, whose triad in C is diminished.
    #[test]
    fn any_other_chord_has_what_the_key_s_own_chords_leave() {
        assert!((share_in("F# A# C#", C_MAJOR) - 0.0035).abs() < 1e-12);
        assert_eq!(figure_in("F# A# C#", "C", Mode::Major), None);
    }
}
