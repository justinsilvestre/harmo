//! A rule about the keys in which a chord may be heard, given the key the music holds before it.

use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::hooks::{Admitted, KeyAdmitContext, KeyHook, NotAdmitted};
use crate::engine::rule::{Citation, Hook, Principle, Rule, Topic};
use crate::pitch::{pitch_class, tpc_name};
use crate::rules::function::vocabulary::interpret;
use crate::rules::key::in_play::key_of_augmented_sixth;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2007};
use crate::theory::chord::{Chord, QUALITIES};
use crate::theory::key::{Key, Mode};
use std::sync::OnceLock;

pub const RULES: &[Rule] = &[Rule {
    id: "key.entry",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Hear a chord in the key held before it, as the vocabulary allows, or in another key only \
              where the music can enter that key at the chord: where the chord's notes all lie in the \
              new key's scale, or where the chord is also a chord of the key held (diatonic, borrowed, \
              applied or chromatic there, its notes respelled if need be), a common chord, or where it is \
              an augmented sixth chord leading to the new key's dominant. The first \
              chord of the piece, before any key is held, may be heard in any key.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 302, 304 (a modulation enters the new key through a chord common to both keys, or at a chord that functions more naturally in the new key)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 383 (an augmented sixth chord makes it clear to the listener that a modulation has occurred)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 313–314, 370–371, 406–407 (secondary, borrowed, Neapolitan and enharmonically reinterpreted chords as common chords)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "pp. 453, 457, 460 (a pivot chord diatonic in one key and chromatic in the other, or reinterpreted enharmonically)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 256 (a secondary function chord is named in the main key of the passage)",
        },
        Citation {
            source: TEMPERLEY_2007,
            locator: "p. 83 (at the start of a piece every key is equally probable)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 21 (Beethoven's First Symphony opens with V7–I of F in C)",
        },
    ],
    principles: &[Principle {
        about: "not_entered",
        text: "A chord is heard in the key the music holds, or as the way into a new key: a chord of the new key's own scale, or a chord that the old key also has, diatonic, borrowed, applied or chromatic there, as when an altered or enharmonically respelled chord serves as the common chord. An augmented sixth chord is a way in as well, since it leads to the new key's dominant. Heard in a key that is neither held nor being entered this way, the chord would belong to no key the listener knows.",
        citation: 2,
        pages: "pp. 313–314, 370–371, 406–407",
    }],
    explainers: &[Explainer::KeyAdmit(assess)],
    params: &[],
    hooks: &[Hook::Key(KeyHook::Admit(admits))],
}];

fn admits(context: &KeyAdmitContext, params: &[f64]) -> Result<Admitted, NotAdmitted> {
    assess(context, params, &mut Silent)
}

/// Admits a reading in the key held, or a reading in another key whose chord lies in that key's scale or is a
/// chord of the key held, or an augmented sixth of the other key. Records a reading it does not admit, with the two keys and the chord.
pub fn assess<R: Recorder>(
    context: &KeyAdmitContext,
    _: &[f64],
    recorder: &mut R,
) -> Result<Admitted, NotAdmitted> {
    let Some(held) = context.held else { return Ok(Admitted::FirstChord) };
    let (chord, key) = (context.next.chord, context.next.function.key);
    if key == held {
        return Ok(Admitted::KeyHeld);
    }
    let Some(outside) = NotAdmitted::of(context.next) else { return Ok(Admitted::InScale) };
    if is_chord_of(chord, held) {
        return Ok(Admitted::CommonChord);
    }
    if key_of_augmented_sixth(chord) == Some(key) {
        return Ok(Admitted::AugmentedSixth);
    }
    if R::ON {
        let finding = Finding::new("not_entered")
            .value("held", held.name())
            .value("key", key.name())
            .value("root", tpc_name(chord.root))
            .value("quality", chord.quality.label())
            .condition("outside_new_scale", Bears::Against)
            .condition("not_a_chord_of_key_held", Bears::Against);
        recorder.record(finding);
    }
    Err(outside)
}

/// Reports whether the chord's pitch classes are those of a chord that the vocabulary reads in the key,
/// whatever its spelling, so that an enharmonically respelled chord counts.
pub fn is_chord_of(chord: Chord, key: Key) -> bool {
    let shift = pitch_class(key.tonic);
    let mask = pitch_classes(chord);
    let relative = ((mask >> shift) | (mask << (12 - shift))) & 0xfff;
    let table = &chord_tables()[mode_index(key.mode)];
    table[relative as usize / 64] & (1 << (relative % 64)) != 0
}

/// For each mode, the set of pitch-class sets, relative to the tonic, of the chords the vocabulary reads in a
/// key of that mode, as a bitmap of the 4096 sets.
fn chord_tables() -> &'static [[u64; 64]; 2] {
    static TABLES: OnceLock<[[u64; 64]; 2]> = OnceLock::new();
    TABLES.get_or_init(|| [Mode::Major, Mode::Minor].map(chord_table))
}

fn chord_table(mode: Mode) -> [u64; 64] {
    let key = Key::new(0, mode);
    let mut table = [0u64; 64];
    for root in -14..=14 {
        for &quality in &QUALITIES {
            let chord = Chord::new(key.tonic + root, quality);
            if !interpret(key, chord).is_empty() {
                let mask = pitch_classes(chord) as usize;
                table[mask / 64] |= 1 << (mask % 64);
            }
        }
    }
    table
}

fn mode_index(mode: Mode) -> usize {
    match mode {
        Mode::Major => 0,
        Mode::Minor => 1,
    }
}

/// The chord's pitch classes as a 12-bit set, C as the lowest bit.
fn pitch_classes(chord: Chord) -> u16 {
    chord.members().fold(0, |mask, member| mask | 1 << pitch_class(member))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::{Category, Function, Reading};
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Quality;

    fn chord(root: &str, quality: Quality) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), quality)
    }

    fn key(tonic: &str, mode: &str) -> Key {
        Key::parse(tonic, mode).unwrap()
    }

    fn admitted(held: Key, reading: Reading) -> bool {
        admits(&KeyAdmitContext { held: Some(held), next: &reading }, &[]).is_ok()
    }

    fn applied(chord: Chord, key: Key, tonicized: Key) -> Reading {
        Reading { chord, function: Function { key, tonicized: Some(tonicized), category: Category::Applied } }
    }

    #[test]
    fn a_chord_diatonic_in_the_new_key_may_enter_it() {
        let reading = Reading {
            chord: chord("F#", Quality::Diminished),
            function: Function::diatonic(key("G", "major")),
        };
        assert!(admitted(key("C", "major"), reading));
    }

    #[test]
    fn an_applied_chord_of_the_key_held_may_be_applied_in_a_new_key() {
        // D7 is V7/V in C and V7/IV in A.
        let d7 = chord("D", Quality::DominantSeventh);
        assert!(admitted(key("C", "major"), applied(d7, key("A", "major"), key("D", "major"))));
    }

    #[test]
    fn a_chord_foreign_to_both_keys_is_not_admitted() {
        // F#7, V7/ii in E, is no chord of C major.
        let f_sharp7 = chord("F#", Quality::DominantSeventh);
        assert!(!admitted(key("C", "major"), applied(f_sharp7, key("E", "major"), key("F#", "minor"))));
    }

    #[test]
    fn an_enharmonic_respelling_of_a_chord_of_the_key_held_counts() {
        // G-B-D-E#, the German sixth of B minor, sounds as G7, V7 of C major.
        let german = chord("E#", Quality::GermanSixth);
        let chromatic = Function { key: key("B", "minor"), tonicized: None, category: Category::Chromatic };
        assert!(admitted(key("C", "major"), Reading { chord: german, function: chromatic }));
    }

    #[test]
    fn an_augmented_sixth_of_a_new_key_is_admitted_though_the_key_held_has_no_reading_of_it() {
        // B♭–D–F–G♯, the German sixth of D minor, in E minor.
        let german = chord("G#", Quality::GermanSixth);
        let chromatic = Function { key: key("D", "minor"), tonicized: None, category: Category::Chromatic };
        assert!(admitted(key("E", "minor"), Reading { chord: german, function: chromatic }));
    }

    #[test]
    fn the_first_chord_may_be_heard_in_any_key() {
        let f_sharp7 = chord("F#", Quality::DominantSeventh);
        let reading = applied(f_sharp7, key("E", "major"), key("F#", "minor"));
        assert_eq!(admits(&KeyAdmitContext { held: None, next: &reading }, &[]), Ok(Admitted::FirstChord));
    }

    #[test]
    fn a_reading_in_the_key_held_is_admitted() {
        let reading = applied(chord("F#", Quality::DominantSeventh), key("E", "major"), key("F#", "minor"));
        assert!(admitted(key("E", "major"), reading));
    }
}
