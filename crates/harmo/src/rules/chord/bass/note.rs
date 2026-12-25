//! The rule that decides which note is a chord's bass where it begins, and so its inversion.

use crate::engine::bass::{Bass, BassNote};
use crate::engine::chord::hooks::ChordHook;
use crate::engine::rule::{Citation, Hook, Principle, Rule, Topic};
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;

pub const RULES: &[Rule] = &[Rule {
    id: "chord.bass_note",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Take the lowest chord tone sounding where a chord begins as its bass, which names its inversion. Each \
              member that is later the lowest note on a beat may be the bass too, and is held as another answer.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "ch. 3, pp. 38–44 (a chord's inversion is named by the chord member in the bass)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 115 (the bass note struck with the chord is the primary one; later arpeggiated \
                      bass notes give variety)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 134 (the real bass note depends on metric placement, duration and register)",
        },
    ],
    principles: &[Principle {
        about: "bass",
        text: "A chord's inversion is named by the member in the bass, and the bass note struck with the chord counts most.",
        citation: 1,
        pages: "p. 115",
    }],
    explainers: &[],
    params: &[],
    hooks: &[Hook::Chord(ChordHook::Bass(hear))],
}];

/// Takes a chord tone of the segment's first slice as its bass, where it is the lowest so far.
fn hear(bass: Bass, heard: &BassNote, _: &[f64]) -> Bass {
    let is_lower = bass.note.is_none_or(|(midi, _)| heard.midi < midi);
    if is_lower { Bass { note: Some((heard.midi, heard.tpc)), ..bass } } else { bass }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};

    /// A chord tone of C major where a chord begins.
    fn note(midi: i32, name: &str) -> BassNote {
        let tpc = tpc_from_name(name).unwrap();
        let member = Chord::new(tpc_from_name("C").unwrap(), Quality::Major).member_index(tpc).unwrap();
        BassNote { midi, tpc, member, is_slice_bass: true, metric_level: 4, opens_segment: true }
    }

    #[test]
    fn the_lowest_chord_tone_is_the_bass() {
        let notes = [note(60, "C"), note(43, "G"), note(52, "E")];
        let bass = notes.iter().fold(Bass::default(), |bass, n| hear(bass, n, &[]));
        assert_eq!(bass.note.map(|(midi, _)| midi), Some(43));
    }
}
