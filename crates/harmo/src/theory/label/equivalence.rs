//! The tests that decide whether two Roman numeral labels are notational equivalents.
//!
//! Each test compares the engine's label with one expert label.
//! None of them credits a genuinely different reading, such as a pedal six-four read as V,
//! or a relative or parallel key.

use crate::pitch::pitch_class;
use crate::theory::chord::Quality;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;
use crate::theory::label::Label;

/// Reports whether two labels name a triad and its own seventh chord on the same root,
/// in the same key, with the same tonicization and the same bass note, such as V and V7.
pub fn is_triad_and_its_seventh(a: &Label, b: &Label) -> bool {
    let is_pair = |triad: &Label, seventh: &Label| seventh.quality.triad() == Some(triad.quality);
    let same_chord_place = a.key == b.key && a.tonicized == b.tonicized && a.root == b.root;
    same_chord_place && (is_pair(a, b) || is_pair(b, a)) && pitch_class(a.bass()) == pitch_class(b.bass())
}

/// Reports whether an applied chord X/Y in one key names the same chord as the other label,
/// which is X in the key that Y stands for, such as V/V in C and V in G.
/// Exactly one of the labels must be applied: two plain labels in different keys never match,
/// and neither do the same chord applied from two keys (V/V in C against V/IV in D),
/// which are readings in different keys.
/// A label applied to its own tonic in the other mode, such as VI/i in a major key,
/// is how some analysts write mixture, and matching it would credit a reading in the parallel key,
/// so it is left out.
pub fn is_applied_in_other_key(a: &Label, b: &Label) -> bool {
    let is_applied = |l: &Label| l.tonicized.is_some_and(|t| t.tonic != l.key.tonic);
    let is_applied = (is_applied(a) != is_applied(b)) && !is_parallel_mixture(a) && !is_parallel_mixture(b);
    let same_chord = a.root == b.root && a.quality == b.quality && a.inversion == b.inversion;
    is_applied && same_chord && a.reference_key() == b.reference_key()
}

/// Reports whether one label writes the tonic triad of a key it tonicizes relative to that key,
/// such as I/V or i/ii in C, and the other names the same chord as a diatonic chord of the same key, V or ii.
/// Textbook usage writes the chord that a secondary function tonicizes by its own numeral in the key,
/// V7/vi then vi (Kostka, Payne and Almén 2023, p. 256), and Kostka, Payne and Almén write
/// V65/IV then IV as "equally correct" with V65 then I under a bracket for the key of IV (pp. 288–289).
/// The caller must check that a chord leading into that key comes first
/// ([`crate::readers::tonicization::tonicized_keys::entered_areas`]): without one
/// the expert hears the chord as already in the new key before anything in the music turns there.
/// Only the tonic is credited. Another chord written relative to the key says what it does there,
/// such as IV/V, the subdominant of the key of V, which the plain numeral, I, names as the main tonic;
/// and the chord on its sixth degree after its dominant, such as vi/V, is a secondary function of its own,
/// the deceptive resolution (pp. 286–287).
/// Left out too are a chord with a note outside the key, which a plain numeral would name as another chord,
/// a label applied to its own tonic in the other mode, which is how some analysts write mixture,
/// and the tonic six-four, which may be a cadential six-four decorating the area's dominant (p. 135),
/// as in the tonicized area of p. 278.
pub fn is_tonicized_chord_in_its_key(a: &Label, b: &Label) -> bool {
    let (area, plain) = match (a.tonicized, b.tonicized) {
        (Some(_), None) => (a, b),
        (None, Some(_)) => (b, a),
        _ => return false,
    };
    let Some(tonicized) = area.tonicized else {
        return false;
    };
    let is_six_four = area.quality.triad().is_none() && area.inversion == 2;
    let same_chord =
        area.root == plain.root && area.quality == plain.quality && area.inversion == plain.inversion;
    area.key == plain.key
        && tonicized.tonic != area.key.tonic
        && area.root == tonicized.tonic
        && !is_six_four
        && same_chord
        && is_diatonic(area.chord(), area.key)
}

/// Reports whether a chord applied to a key is its dominant or its leading-tone chord,
/// on the degree a fifth above its tonic or the leading tone.
pub fn is_secondary_function(label: &Label, tonicized: Key) -> bool {
    label.root == tonicized.tonic + 1 || label.root == tonicized.tonic + 5
}

/// Reports whether two labels apply the same leading-tone chord to the same target root in one key,
/// differing only in the target's mode, such as viio7/V and viio7/v.
/// The two name the same pitches, and Kostka, Payne and Almén (2023, p. 297) use these chords
/// to tonicize major or minor triads alike; a half-diminished seventh is left out, since "the viiø7/ may
/// tonicize only major triads" (p. 297).
pub fn is_leading_tone_chord_of_either_mode(a: &Label, b: &Label) -> bool {
    let (Some(target), Some(other)) = (a.tonicized, b.tonicized) else {
        return false;
    };
    let same_chord = a.root == b.root && a.quality == b.quality && a.inversion == b.inversion;
    let is_leading_tone =
        matches!(a.quality, Quality::Diminished | Quality::DiminishedSeventh) && a.root == target.tonic + 5;
    a.key == b.key
        && target.tonic == other.tonic
        && target.mode != other.mode
        && same_chord
        && is_leading_tone
}

/// Reports whether one label is a dominant seventh
/// on the fifth degree and the other the leading-tone triad of the same key and tonicization,
/// while the dominant's root is not sounding (`sounding` holds one bit per pitch class).
/// The two must share a bass, unless the dominant seventh is written in root position:
/// with its root silent, that figure names the implied root rather than a sounding bass.
/// With the root absent, the two name the same sounding pitches.
/// A leading-tone seventh chord adds the dominant's ninth,
/// so it names another chord and is not matched.
pub fn is_rootless_dominant(a: &Label, b: &Label, sounding: u16) -> bool {
    let (dominant, leading) = match (is_dominant_seventh(a), is_dominant_seventh(b)) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ => return false,
    };
    let same_place = a.key == b.key && a.tonicized == b.tonicized;
    let root_is_silent = sounding & (1 << pitch_class(dominant.root)) == 0;
    same_place
        && is_leading_tone_chord(leading)
        && (pitch_class(a.bass()) == pitch_class(b.bass()) || dominant.bass() == dominant.root)
        && root_is_silent
}

/// Reports whether one label is the dominant triad or seventh chord
/// and the other a leading-tone triad or seventh chord of the same key and tonicization,
/// in any inversions: two spellings of one dominant function, such as V7 and viio7.
/// Kostka, Payne and Almén (2023, p. 102) say that moving between the two
/// "is not considered to be a 'progression' at all", since they share the dominant function.
pub fn is_dominant_and_leading_tone_chord(a: &Label, b: &Label) -> bool {
    let is_pair =
        |dominant: &Label, leading: &Label| is_dominant(dominant) && is_leading_tone_family(leading);
    a.key == b.key && a.tonicized == b.tonicized && (is_pair(a, b) || is_pair(b, a))
}

pub fn is_dominant(label: &Label) -> bool {
    matches!(label.quality, Quality::Major | Quality::DominantSeventh)
        && label.root == label.reference_key().tonic + 1
}

/// Reports whether the label is viio, viio7 or viiø7.
pub fn is_leading_tone_family(label: &Label) -> bool {
    matches!(label.quality, Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh)
        && label.root == label.reference_key().tonic + 5
}

fn is_parallel_mixture(label: &Label) -> bool {
    label.tonicized.is_some_and(|t| t.tonic == label.key.tonic && t.mode != label.key.mode)
}

fn is_dominant_seventh(label: &Label) -> bool {
    label.quality == Quality::DominantSeventh && label.root == label.reference_key().tonic + 1
}

/// Reports whether the label is viio: a diminished triad on the leading tone,
/// which lies five fifths above the tonic in either mode.
fn is_leading_tone_chord(label: &Label) -> bool {
    label.quality == Quality::Diminished && label.root == label.reference_key().tonic + 5
}

/// Reports whether the label is a tonic triad in second inversion, such as I64,
/// which may be a cadential six-four (Kostka, Payne and Almén 2023, p. 135).
pub fn is_tonic_six_four(label: &Label) -> bool {
    label.root == label.reference_key().tonic && label.inversion == 2 && label.quality.triad().is_none()
}

/// Reports whether two labels agree on everything but the inversion.
pub fn is_same_but_inversion(a: &Label, b: &Label) -> bool {
    Label { inversion: 0, ..*a } == Label { inversion: 0, ..*b }
}
