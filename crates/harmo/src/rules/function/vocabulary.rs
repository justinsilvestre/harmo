//! The Roman numeral vocabulary: the ways a chord may function in a key.
//!
//! A chord with no entry for a key cannot be read in that key at all,
//! so this table acts as a hard constraint on readings.

use crate::engine::key::hooks::KeyHook;
use crate::engine::model::{Category, Function};
use crate::engine::rule::{Citation, Hook, Rule, Topic};
use crate::rules::sources::{BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023};
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};

pub const RULES: &[Rule] = &[Rule {
    id: "function.vocabulary",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Function,
    summary: "Read chords as diatonic triads and seventh chords, mixture chords, the Neapolitan, \
              augmented sixths, augmented triads on I, IV and V in major, or applied dominants and \
              leading-tone chords of diatonic triads. A diatonic chord has all its notes in the key's \
              scale, in minor in either melodic minor scale. In minor, the dominant seventh on the \
              subtonic is read as V7/III, not as VII7, and three other chords whose notes all lie in \
              those scales are read only as applied to VII: IV7 as V7/VII, the raised vi° and viø7 as \
              viio/VII and viiø7/VII.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 54–62 (diatonic chords in major and minor)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 256–260, 273–276 (secondary dominants and leading-tone chords)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 257, 263 (VII7 in minor usually functions as a dominant of III and is labeled V7/III)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 357–364 (mode mixture and the Neapolitan)",
        },
        Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 382–389 (augmented sixth chords)" },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 422–424 (the raised fifth of V+ leads up by step; secondary dominants such as V+/IV)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 427 (an augmented chord raises the fifth of a major triad, often I, IV or V)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 65 (in minor, scale degrees 6 and 7 are variable)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 384 (when one key of a modulation is minor, the pivot chord may use any note of the ascending or descending melodic minor scale)",
        },
    ],
    principles: &[],
    explainers: &[],
    params: &[],
    hooks: &[Hook::Key(KeyHook::Interpret(interpret))],
}];

use Category::{Chromatic, Diatonic, Mixture};
use Quality::*;

/// (root in fifths above the tonic, quality, category).
type Entry = (i32, Quality, Category);

const MAJOR: &[Entry] = &[
    (0, Major, Diatonic),
    (2, Minor, Diatonic),
    (4, Minor, Diatonic),
    (-1, Major, Diatonic),
    (1, Major, Diatonic),
    (3, Minor, Diatonic),
    (5, Diminished, Diatonic),
    (0, MajorSeventh, Diatonic),
    (2, MinorSeventh, Diatonic),
    (4, MinorSeventh, Diatonic),
    (-1, MajorSeventh, Diatonic),
    (1, DominantSeventh, Diatonic),
    (3, MinorSeventh, Diatonic),
    (5, HalfDiminishedSeventh, Diatonic),
    (0, Minor, Mixture),
    (2, Diminished, Mixture),
    (2, HalfDiminishedSeventh, Mixture),
    (-3, Major, Mixture),
    (-3, MajorSeventh, Mixture),
    (-1, Minor, Mixture),
    (-1, MinorSeventh, Mixture),
    (1, Minor, Mixture),
    (-4, Major, Mixture),
    (-4, MajorSeventh, Mixture),
    (-2, Major, Mixture),
    (5, DiminishedSeventh, Mixture),
    (-5, Major, Chromatic),
    (1, Augmented, Chromatic),
    (0, Augmented, Chromatic),
    (-1, Augmented, Chromatic),
    (6, ItalianSixth, Chromatic),
    (6, GermanSixth, Chromatic),
    (2, FrenchSixth, Chromatic),
];

/// Has no VII7, so that the dominant seventh on the subtonic is read only as V7/III.
/// Every diatonic entry belongs to the key as `theory::diatonic` defines it, but some chords that also
/// belong to it are not read as diatonic: IV7, read as V7/VII; the raised vi° and viø7, read as leading-tone
/// chords of VII; ii7 and the major seventh on the subtonic, which have no reading. Reading the first four
/// as diatonic was measured and rejected, since it offered more unexplained alternatives and fewer of both
/// experts' chords where they differ.
const MINOR: &[Entry] = &[
    (0, Minor, Diatonic),
    (2, Diminished, Diatonic),
    (-3, Major, Diatonic),
    (-1, Minor, Diatonic),
    (1, Minor, Diatonic),
    (1, Major, Diatonic),
    (-4, Major, Diatonic),
    (-2, Major, Diatonic),
    (5, Diminished, Diatonic),
    (-3, Augmented, Diatonic),
    (-1, Major, Diatonic),
    (2, Minor, Diatonic),
    (0, MinorSeventh, Diatonic),
    (0, MinorMajorSeventh, Diatonic),
    (2, HalfDiminishedSeventh, Diatonic),
    (-3, MajorSeventh, Diatonic),
    (-1, MinorSeventh, Diatonic),
    (1, MinorSeventh, Diatonic),
    (1, DominantSeventh, Diatonic),
    (-4, MajorSeventh, Diatonic),
    (5, DiminishedSeventh, Diatonic),
    (5, HalfDiminishedSeventh, Diatonic),
    (0, Major, Mixture),
    (-5, Major, Chromatic),
    (6, ItalianSixth, Chromatic),
    (6, GermanSixth, Chromatic),
    (2, FrenchSixth, Chromatic),
];

/// Degrees that may be tonicized, as (tonic in fifths above the key's tonic, mode of the target).
const MAJOR_TARGETS: &[(i32, Mode)] =
    &[(2, Mode::Minor), (4, Mode::Minor), (-1, Mode::Major), (1, Mode::Major), (3, Mode::Minor)];
const MINOR_TARGETS: &[(i32, Mode)] =
    &[(-3, Mode::Major), (-1, Mode::Minor), (1, Mode::Major), (-4, Mode::Major), (-2, Mode::Major)];

/// Applied functions within the tonicized key: V, V7, viio, viio7 and viiø7.
const APPLIED: &[(i32, Quality)] =
    &[(1, Major), (1, DominantSeventh), (5, Diminished), (5, DiminishedSeventh), (5, HalfDiminishedSeventh)];

pub fn interpret(key: Key, chord: Chord) -> Vec<Function> {
    let (entries, targets) = vocabulary_of(key);
    let root = chord.root - key.tonic;
    let local = entries
        .iter()
        .filter(|(r, q, _)| *r == root && *q == chord.quality)
        .map(|&(_, _, category)| Function { key, tonicized: None, category });
    let mut readings: Vec<Function> = local.collect();
    if readings.iter().any(|function| function.category == Diatonic) {
        return readings;
    }
    for &(offset, mode) in targets {
        let is_applied = APPLIED.iter().any(|&(r, q)| r == root - offset && q == chord.quality);
        if is_applied {
            let tonicized = Some(Key::new(key.tonic + offset, mode));
            readings.push(Function { key, tonicized, category: Category::Applied });
        }
    }
    readings
}

/// Chords named by way of a degree besides its dominants, as fifths above the degree: its ii, IV, vi and VI, and its augmented sixths.
/// Its own triad has a numeral in the key. The books give no other: III and VII of a degree, or a minor v.
const BESIDE_DOMINANTS: &[i32] = &[2, -1, 3, -4, 6];

/// The readings of the chord by way of a degree of the key, whose triad is heard as a tonic for a while: iiø65/iii, IV/VI or V65/♭VI.
/// The chord is a dominant or one of `BESIDE_DOMINANTS` that `interpret` reads in the degree's own key. The chords of such a passage
/// "may include chords other than applied dominants", and "may be labeled in relation to the tonicized key" (Burstein and Straus
/// 2016, p. 386); "secondary functions other than V, vii°, and vi also occur occasionally" (Kostka, Payne and Almén 2023, p. 297).
/// The chord says nothing of the degree by itself, so that `interpret` leaves out those that it doesn't read as dominants of the
/// degree: they hold only where the music is heard to visit it.
pub fn interpret_within_degrees(key: Key, chord: Chord) -> Vec<Function> {
    let goals = vocabulary_of(key).0.iter().filter_map(|&(offset, quality, _)| {
        let mode = match quality {
            Major => Mode::Major,
            Minor => Mode::Minor,
            _ => return None,
        };
        (offset != 0).then_some(Key::new(key.tonic + offset, mode))
    });
    let is_named = |goal: &Key| {
        let root = chord.root - goal.tonic;
        APPLIED.contains(&(root, chord.quality)) || BESIDE_DOMINANTS.contains(&root)
    };
    let is_read = |goal: &Key| interpret(*goal, chord).iter().any(|function| function.tonicized.is_none());
    goals
        .filter(|goal| is_named(goal) && is_read(goal))
        .map(|goal| Function { key, tonicized: Some(goal), category: Category::Applied })
        .collect()
}

/// Reports whether `interpret` reads the chord as a diatonic chord of the key, without collecting its readings.
pub fn reads_as_diatonic(key: Key, chord: Chord) -> bool {
    let root = chord.root - key.tonic;
    vocabulary_of(key)
        .0
        .iter()
        .any(|&(r, q, category)| r == root && q == chord.quality && category == Diatonic)
}

/// The keys in which `interpret` may read a chord as applied to the degree.
pub fn keys_that_tonicize(degree: Key) -> impl Iterator<Item = Key> {
    let of_mode = move |mode: Mode| {
        let targets = vocabulary_of(Key::new(degree.tonic, mode)).1.iter();
        targets
            .filter(move |(_, target)| *target == degree.mode)
            .map(move |(offset, _)| Key::new(degree.tonic - offset, mode))
    };
    [Mode::Major, Mode::Minor].into_iter().flat_map(of_mode)
}

/// The chords of the vocabulary in the key's mode, and the degrees that may be tonicized.
fn vocabulary_of(key: Key) -> (&'static [Entry], &'static [(i32, Mode)]) {
    match key.mode {
        Mode::Major => (MAJOR, MAJOR_TARGETS),
        Mode::Minor => (MINOR, MINOR_TARGETS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::QUALITIES;
    use crate::theory::diatonic::is_diatonic;

    fn chord(root: &str, quality: Quality) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), quality)
    }

    /// Lists the entries of a mode's table whose category disagrees with whether their notes lie in the key.
    fn entries_disagreeing_with_the_scale(mode: &str, entries: &[Entry]) -> Vec<Entry> {
        let key = Key::parse("C", mode).unwrap();
        let disagrees = |&&(root, quality, category): &&Entry| {
            is_diatonic(Chord::new(key.tonic + root, quality), key) != (category == Diatonic)
        };
        entries.iter().filter(disagrees).copied().collect()
    }

    #[test]
    fn a_major_entry_is_diatonic_exactly_when_its_notes_lie_in_the_key() {
        assert_eq!(entries_disagreeing_with_the_scale("major", MAJOR), vec![]);
    }

    #[test]
    fn a_minor_entry_is_diatonic_exactly_when_its_notes_lie_in_the_key() {
        assert_eq!(entries_disagreeing_with_the_scale("minor", MINOR), vec![]);
    }

    #[test]
    fn reading_as_diatonic_agrees_with_the_readings_interpreted() {
        let keys = ["major", "minor"].map(|mode| Key::parse("C", mode).unwrap());
        let chords =
            (-14..=14).flat_map(|root| QUALITIES.iter().map(move |&quality| Chord::new(root, quality)));
        let all: Vec<(Key, Chord)> = chords.flat_map(|chord| keys.map(|key| (key, chord))).collect();
        let interpreted =
            |&(key, chord): &(Key, Chord)| interpret(key, chord).iter().any(|f| f.category == Diatonic);
        let disagreeing = all.iter().filter(|each| reads_as_diatonic(each.0, each.1) != interpreted(each));
        assert_eq!(disagreeing.count(), 0);
    }

    #[test]
    fn the_chords_of_the_minor_scales_not_read_as_diatonic_are_the_six_left_out() {
        let c = Key::parse("C", "minor").unwrap();
        let roots = (-6..=6).map(|fifths| c.tonic + fifths);
        let chords = roots.flat_map(|root| QUALITIES.iter().map(move |&quality| Chord::new(root, quality)));
        let mut missing: Vec<Chord> = chords
            .filter(|&each| is_diatonic(each, c) && !interpret(c, each).contains(&Function::diatonic(c)))
            .collect();
        missing.sort();
        let mut left_out = vec![
            chord("F", DominantSeventh),
            chord("D", MinorSeventh),
            chord("A", Diminished),
            chord("A", HalfDiminishedSeventh),
            chord("Bb", DominantSeventh),
            chord("Bb", MajorSeventh),
        ];
        left_out.sort();
        assert_eq!(missing, left_out);
    }

    #[test]
    fn secondary_dominant_tonicizes_the_dominant() {
        let c = Key::parse("C", "major").unwrap();
        let g = Key::parse("G", "major").unwrap();
        assert_eq!(
            interpret(c, chord("D", DominantSeventh)),
            vec![Function { key: c, tonicized: Some(g), category: Category::Applied }]
        );
    }

    #[test]
    fn diatonic_chords_are_not_also_read_as_applied() {
        let c = Key::parse("C", "major").unwrap();
        assert_eq!(interpret(c, chord("C", Major)), vec![Function::diatonic(c)]);
    }

    #[test]
    fn chords_outside_the_vocabulary_have_no_reading() {
        let c = Key::parse("C", "major").unwrap();
        assert!(interpret(c, chord("F#", Major)).is_empty());
    }

    #[test]
    fn subtonic_dominant_seventh_in_minor_tonicizes_the_mediant() {
        let c = Key::parse("C", "minor").unwrap();
        let e_flat = Key::parse("Eb", "major").unwrap();
        assert_eq!(
            interpret(c, chord("Bb", DominantSeventh)),
            vec![Function { key: c, tonicized: Some(e_flat), category: Category::Applied }]
        );
    }

    #[test]
    fn subtonic_triad_in_minor_stays_diatonic() {
        let c = Key::parse("C", "minor").unwrap();
        assert_eq!(interpret(c, chord("Bb", Major)), vec![Function::diatonic(c)]);
    }

    #[test]
    fn augmented_tonic_is_chromatic_in_major() {
        let c = Key::parse("C", "major").unwrap();
        assert_eq!(
            interpret(c, chord("C", Augmented)),
            vec![Function { key: c, tonicized: None, category: Chromatic }]
        );
    }

    #[test]
    fn german_sixth_is_chromatic_in_minor() {
        let c = Key::parse("C", "minor").unwrap();
        assert_eq!(
            interpret(c, chord("F#", GermanSixth)),
            vec![Function { key: c, tonicized: None, category: Chromatic }]
        );
    }
}
