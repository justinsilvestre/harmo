//! Rules about the key signature as evidence for the key of each passage.

use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::KeySliceContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::rule::{Citation, Hook, Principle, Rule, Topic};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::sources::{
    BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001, TEMPERLEY_2007,
};
use crate::score::model::KeySignature;
use crate::score::slicing::Slice;
use crate::theory::key::{Key, Mode};

pub const RULES: &[Rule] = &[Rule {
    id: "key.signature",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer the keys of the key signature in force: its major key and its relative \
              minor. Each slice in a named key earns its duration. The signature names the main key \
              of a piece and is usually kept through its modulations, so other keys must be \
              supported by the music itself. A tonal piece usually opens on the tonic of its main \
              key, so the lowest note of the opening narrows which of the signature's keys it names. \
              On the tonic of the major key, the signature names that key alone, since a major-mode \
              piece seldom turns to its relative minor. On the tonic of the relative minor, or on any \
              other note, it names both keys, since minor-mode music tends toward its relative major. \
              On the second degree of the major scale, such as D under a signature without sharps or \
              flats, the piece is read as having a Dorian signature, one flat short of its minor key, \
              which older music often uses, and the signature names that minor key alone.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 6 (a key signature indicates the key); p. 11 (a major key and its relative minor share a signature); p. 306 (the signature of the main key is usually kept through modulations)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 105 (minor-mode music tends to drift toward the relative major); p. 300 (modulations between relative keys are common, especially from minor to relative major); p. 339 (the secondary key of a major-mode sonata is V, of a minor-mode one III)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 362, n. 6 (the key signature shows the main key of a piece)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 170 (Vos and Van Geenen's key-finder gives the first pitch extra weight for the key of which it is the tonic); p. 193 (a primacy factor plausibly operates in key-finding at the beginnings of pieces)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 7 (with few exceptions a tonal work starts with the tonic of the home key)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 368 (pieces usually begin and end in the same key, the main key)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 348, n. 98 (a composer's conventional use of a \"Dorian\" key signature, with one flat fewer than the home key)",
        },
        Citation {
            source: TEMPERLEY_2007,
            locator: "p. 201 (in modal styles a piece on the C major scale may have its tonal center on D, the Dorian mode)",
        },
    ],
    principles: &[Principle {
        about: "signature",
        text: "The key signature shows the main key of a piece and is usually kept through its modulations, so another key has to be shown by the music itself.",
        citation: 0,
        pages: "p. 306",
    }],
    explainers: &[Explainer::KeySlice(assess_signature)],
    default_weight: 0.1,
    params: &[],
    hooks: &[Hook::Key(KeyHook::Slice(signature_key))],
}];

/// The Dorian tonic's distance above the tonic of the signature's major key, in fifths.
const DORIAN_TONIC: i32 = 2;

/// The keys that a signature names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NamedKeys {
    MajorAndRelativeMinor,
    Major,
    DorianMinor,
}

fn signature_key(context: &KeySliceContext, params: &[f64]) -> f32 {
    assess_signature(context, params, &mut Silent)
}

/// Scores a slice as `signature_key` does, and records the signature, the keys it names
/// and whether the reading's key is among them.
pub fn assess_signature<R: Recorder>(context: &KeySliceContext, _: &[f64], recorder: &mut R) -> f32 {
    let Some(signature) = context.slice.key_signature else { return 0.0 };
    let named = named_keys(context.slices, context.index, signature);
    let is_named = names_key(named, signature, context.reading.function.key);
    let score = if is_named { context.slice.duration as f32 } else { 0.0 };
    if R::ON {
        let named_names: Vec<String> = [Mode::Major, Mode::Minor]
            .into_iter()
            .flat_map(|mode| (0..12).map(move |pc| (pc, mode)))
            .filter_map(|(pc, mode)| {
                let tonic = (signature.fifths - 7..signature.fifths + 7).find(|&t| pitch_class(t) == pc)?;
                let key = Key::new(tonic, mode);
                names_key(named, signature, key).then(|| key.name())
            })
            .collect();
        let opening = match named {
            NamedKeys::Major => Some("opens_on_tonic"),
            NamedKeys::DorianMinor => Some("opens_on_second_degree"),
            NamedKeys::MajorAndRelativeMinor => None,
        };
        let finding = Finding::new("signature", score)
            .at(context.index)
            .value("fifths", signature.fifths)
            .value("names", named_names)
            .condition_if(is_named, "names_key", Bears::For)
            .condition_if(opening.is_some(), opening.unwrap_or(""), Bears::Neither);
        recorder.record(finding);
    }
    score
}

/// Returns the keys that the signature names, as the lowest note of the piece's first sounding slice decides,
/// once that slice has been heard by slice `index` and the piece opened under the same signature.
fn named_keys(slices: &[Slice], index: usize, signature: KeySignature) -> NamedKeys {
    let Some(opening) = opening_bass(&slices[..=index]) else { return NamedKeys::MajorAndRelativeMinor };
    let is_under_signature = opening.0.key_signature.is_some_and(|s| s.fifths == signature.fifths);
    let is_degree =
        |fifths: i32| is_under_signature && pitch_class(opening.1) == pitch_class(signature.fifths + fifths);
    if is_degree(0) {
        NamedKeys::Major
    } else if is_degree(DORIAN_TONIC) {
        NamedKeys::DorianMinor
    } else {
        NamedKeys::MajorAndRelativeMinor
    }
}

/// Returns the first sounding slice among the given slices and the spelling of its lowest note.
fn opening_bass(slices: &[Slice]) -> Option<(&Slice, Tpc)> {
    let first = slices.iter().find(|s| !s.notes.is_empty())?;
    first.notes.iter().min_by_key(|note| note.midi).map(|note| (first, note.tpc))
}

/// Reports whether a key is among those named, in its own mode.
fn names_key(named: NamedKeys, signature: KeySignature, key: Key) -> bool {
    let tonic = match (named, key.mode) {
        (NamedKeys::MajorAndRelativeMinor | NamedKeys::Major, Mode::Major) => signature.fifths,
        (NamedKeys::MajorAndRelativeMinor, Mode::Minor) => signature.fifths + 3,
        (NamedKeys::DorianMinor, Mode::Minor) => signature.fifths + DORIAN_TONIC,
        _ => return false,
    };
    pitch_class(tonic) == pitch_class(key.tonic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::{Function, Reading};
    use crate::engine::test_layers::pitch_of;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;
    use crate::theory::chord::{Chord, Quality};

    /// Scores a two-beat slice under the given signature, read in the given key.
    fn score(fifths: Option<i32>, tonic: &str, mode: Mode) -> f32 {
        score_after(fifths, None, fifths, (tonic, mode))
    }

    /// Scores a two-beat slice under the signature `fifths`, read in the given key,
    /// after a piece opens over `bass`, if any, under the signature `opening`.
    fn score_after(opening: Option<i32>, bass: Option<&str>, fifths: Option<i32>, key: (&str, Mode)) -> f32 {
        let slices = [slice(bass, opening), slice(None, fifths)];
        score_slice(&slices, 1, key)
    }

    /// Scores a two-beat rest under the signature `fifths`, read in the given key,
    /// before the piece's first note, `bass`, sounds.
    fn score_before_opening(fifths: Option<i32>, bass: &str, key: (&str, Mode)) -> f32 {
        let slices = [slice(None, fifths), slice(Some(bass), fifths)];
        score_slice(&slices, 0, key)
    }

    /// Returns a two-beat slice sounding `bass` alone, if any, under the signature `fifths`.
    fn slice(bass: Option<&str>, fifths: Option<i32>) -> Slice {
        let note = |name: &str| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 50,
            attacked: true,
            onset_level: 4,
            part: 0,
            voice: 1,
            melody: false,
        };
        Slice {
            start: 0.0,
            duration: 2.0,
            notes: bass.map(note).into_iter().collect(),
            measure: 0,
            metric_level: 0,
            phrase: 0,
            key_signature: fifths.map(|fifths| KeySignature { start: 0.0, fifths }),
            replaces_ending: None,
        }
    }

    /// Scores slice `index` read in the given key.
    fn score_slice(slices: &[Slice], index: usize, key: (&str, Mode)) -> f32 {
        let key = Key::new(tpc_from_name(key.0).unwrap(), key.1);
        let chord = Chord::new(tpc_from_name("G").unwrap(), Quality::Major);
        let reading = Reading { chord, function: Function::diatonic(key) };
        let pitch = pitch_of(slices);
        signature_key(&KeySliceContext::at((slices, &pitch), index, &reading, false), &[])
    }

    #[test]
    fn major_key_of_the_signature_earns_the_slice_duration() {
        assert_eq!(score(Some(-3), "Eb", Mode::Major), 2.0);
    }

    #[test]
    fn relative_minor_of_the_signature_earns_the_slice_duration() {
        assert_eq!(score(Some(-3), "C", Mode::Minor), 2.0);
    }

    #[test]
    fn parallel_minor_of_the_signature_earns_nothing() {
        assert_eq!(score(Some(-3), "Eb", Mode::Minor), 0.0);
    }

    #[test]
    fn enharmonic_spelling_of_the_tonic_counts() {
        assert_eq!(score(Some(6), "Gb", Mode::Major), 2.0);
    }

    #[test]
    fn other_keys_earn_nothing() {
        assert_eq!(score(Some(-3), "Bb", Mode::Major), 0.0);
    }

    #[test]
    fn dorian_minor_earns_when_the_piece_opens_on_its_tonic() {
        assert_eq!(score_after(Some(-1), Some("G"), Some(-1), ("G", Mode::Minor)), 2.0);
    }

    #[test]
    fn major_key_earns_nothing_when_the_piece_opens_on_the_dorian_tonic() {
        assert_eq!(score_after(Some(-1), Some("G"), Some(-1), ("F", Mode::Major)), 0.0);
    }

    #[test]
    fn dorian_minor_earns_nothing_when_the_piece_opens_elsewhere() {
        assert_eq!(score_after(Some(-1), Some("F"), Some(-1), ("G", Mode::Minor)), 0.0);
    }

    #[test]
    fn a_later_signature_is_not_read_as_dorian() {
        assert_eq!(score_after(Some(1), Some("E"), Some(2), ("E", Mode::Minor)), 0.0);
    }

    #[test]
    fn major_key_earns_when_the_piece_opens_on_its_tonic() {
        assert_eq!(score_after(Some(-3), Some("Eb"), Some(-3), ("Eb", Mode::Major)), 2.0);
    }

    #[test]
    fn relative_minor_earns_nothing_when_the_piece_opens_on_the_major_tonic() {
        assert_eq!(score_after(Some(-3), Some("Eb"), Some(-3), ("C", Mode::Minor)), 0.0);
    }

    #[test]
    fn relative_major_earns_when_the_piece_opens_on_the_minor_tonic() {
        assert_eq!(score_after(Some(-3), Some("C"), Some(-3), ("Eb", Mode::Major)), 2.0);
    }

    #[test]
    fn a_later_signature_names_both_keys() {
        assert_eq!(score_after(Some(-3), Some("Eb"), Some(-2), ("G", Mode::Minor)), 2.0);
    }

    #[test]
    fn an_opening_not_yet_heard_leaves_both_keys_named() {
        assert_eq!(score_before_opening(Some(-3), "Eb", ("C", Mode::Minor)), 2.0);
    }

    #[test]
    fn a_score_without_a_signature_earns_nothing() {
        assert_eq!(score(None, "C", Mode::Major), 0.0);
    }
}
