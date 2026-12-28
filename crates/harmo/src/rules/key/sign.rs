//! What brings a key into play: the signs of a new key in the notes, on trial in the search that holds
//! hypotheses by evidence (`--key-entry-sign 1`).
//!
//! A listener goes on hearing the key held until something in the notes points to another. A reading in
//! another key than the one held opens only where one of these signs points to that key:
//! - **the point of modulation**: the chord functions more naturally in the new key than in the old: it is a
//!   diatonic chord of the new key, and the key held reads it only as applied to the new key's tonic, as F♯° is
//!   vii°6 in G "but only as a secondary leading-tone chord in C" (Kostka, Payne and Almén 2023, p. 304) and A7 is
//!   V7 in D and V7/V in G (p. 313), or only as borrowed from the new key where the two are parallel; or the
//!   key held has no reading of it and it is the new key's tonic or dominant, as where a phrase begins directly
//!   in a new key (pp. 322–323);
//! - **the new key's tonic after its dominant**: the chord is the new key's tonic and follows a dominant of it, as
//!   the subtonic of a minor key stands as the dominant of its relative major (p. 305): the line between
//!   tonicization and modulation "is not clearly defined", and a very short passage tonicizing a key can make a
//!   convincing modulation (p. 298); a dominant followed by its tonic is the progression of a cadence, which
//!   confirms a key (Caplin 2024, p. 588);
//! - **the new key's cadential six-four**: the chord is the new key's tonic triad with its fifth in the bass,
//!   which often marks the point of modulation (p. 304), and before that bass moves the new key's leading tone
//!   sounds over the same bass, as the six-four resolves to the dominant (p. 135; p. 299 names the cadential
//!   I64–V in the new key among the signs of a modulation);
//! - **a common chord before the point**: the chord is diatonic in both keys and, within the two quarter notes
//!   a rule may hear ahead, a note sounds that the new key's scale has and the old key's lacks, the accidental
//!   that often marks the point of modulation, one chord after the common chord (p. 304; p. 299 on accidentals);
//! - **an augmented sixth chord of the new key**: its two tones a half step from the dominant approach it from both
//!   sides, and it "is frequently used just after a modulation to make it clear to the listener that a modulation has, in
//!   fact, occurred" (pp. 382–383). It needs no reading in the key held.
//!
//! For every sign, the chord's notes foreign to the key held must sound by the look-ahead: the chord at the point
//! of modulation "contains an accidental not found in the first key" (p. 304), heard and not only named.
//!
//! At the start of the piece, before any key is held, a chord brings into play the keys of which it is the tonic or
//! the dominant (a guideline for beginning a piece, Kostka, Payne and Almén 2023, p. 180).
//!
//! One test takes a key out of play again, at a new chord heard in it: `returns_to_key_before`.

use crate::engine::listened::examined;
use crate::engine::model::{Category, Reading};
use crate::memory::bass::LEAP;
use crate::memory::key::KeyHeld;
use crate::pitch::Tpc;
use crate::rules::function::vocabulary::{interpret, reads_as_diatonic};
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::rules::key::in_play::key_of_augmented_sixth;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::Key;
use std::sync::OnceLock;

/// How far past the slice it judges a rule may hear, in quarter notes.
pub const LOOK_AHEAD: f64 = 2.0;
/// The weakest metric level of a cadence's arrival that bears an area out (3 = mid-measure in duple meters).
const STRONG_BEAT: u8 = 3;

/// Why a key is in play for a reading opening on a slice, or `None` where nothing points to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    /// The key is the one held.
    Held,
    /// No key is held yet, and the chord is the key's tonic or dominant.
    Opening,
    /// The chord functions as a diatonic chord in the new key and not in the key held.
    PointOfModulation,
    /// The chord is the new key's tonic triad with its fifth in the bass, resolving over that bass to the dominant.
    TonicSixFour,
    /// The chord is the new key's tonic, after a dominant of it.
    TonicAfterDominant,
    /// A common chord, with a note of the new key foreign to the old within the look-ahead.
    CommonChordBeforeAccidental,
    /// The chord is an augmented sixth leading to the new key's dominant.
    AugmentedSixth,
}

/// A sign with what its test found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SignFound {
    pub sign: Sign,
    /// A note for each member of the chord foreign to the key held.
    pub foreign: HeardNotes,
    /// What else the test read: for a tonic six-four, its bass, as first and last heard, and the leading tone that comes over it; for a common chord, the
    /// note of the new key foreign to the old that follows.
    pub also: HeardNotes,
}

impl SignFound {
    pub fn notes(&self) -> impl Iterator<Item = HeardNote> + '_ {
        self.foreign.iter().chain(self.also.iter())
    }
}

/// Why no sign brings in a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoSign {
    /// No key is held yet, and the chord is neither the key's tonic nor its dominant.
    NotOpening,
    /// The member of the chord given is foreign to the key held and does not sound by the look-ahead, which every sign needs.
    ForeignSilent(Tpc),
    /// The chord's notes foreign to the key held sound, but it is none of `Sign::AFTER_A_KEY`.
    NoneOf,
}

impl Sign {
    /// The signs looked for once a key is held, in order.
    pub const AFTER_A_KEY: [Sign; 5] = [
        Sign::PointOfModulation,
        Sign::TonicSixFour,
        Sign::TonicAfterDominant,
        Sign::CommonChordBeforeAccidental,
        Sign::AugmentedSixth,
    ];
}

/// Returns the sign that brings `next`'s key into play after a history holding `held` (none at the start of
/// the piece) whose last segment is read as `previous`, over `bass`, on slice `index`.
pub fn sign_of(
    held: Option<Key>,
    previous: Option<Reading>,
    next: (&Reading, Tpc),
    (slices, index): (&[Slice], usize),
) -> Option<Sign> {
    sign_of_heard(held, previous, next, (slices, index, &NotesAhead::default())).ok().map(|found| found.sign)
}

/// Returns the sign that `sign_of` returns with what its test found, or why there is none, reading the notes ahead of the
/// slice from `ahead`, which must have been read at this slice only, so that the tests made at one slice read them once.
pub fn sign_of_heard(
    held: Option<Key>,
    previous: Option<Reading>,
    (next, bass): (&Reading, Tpc),
    (slices, index, ahead): (&[Slice], usize, &NotesAhead),
) -> Result<SignFound, NoSign> {
    let (chord, key) = (next.chord, next.function.key);
    let nothing = HeardNotes::default();
    let by_chord_alone = |sign| Ok(SignFound { sign, foreign: nothing, also: nothing });
    let Some(held) = held else {
        return match is_opening_chord(chord, key) {
            true => by_chord_alone(Sign::Opening),
            false => Err(NoSign::NotOpening),
        };
    };
    if key == held {
        return by_chord_alone(Sign::Held);
    }
    let foreign = foreign_members(chord, held, |member| ahead.first(slices, index, member))
        .map_err(NoSign::ForeignSilent)?;
    let found = |sign, also| Ok(SignFound { sign, foreign, also });
    let diatonic_new = is_diatonic_chord(chord, key);
    if diatonic_new && points_from(chord, held, key) {
        return found(Sign::PointOfModulation, nothing);
    }
    let is_tonic = chord.root == key.tonic && next.function.tonicized.is_none() && diatonic_new;
    let is_triad = matches!(chord.quality, Quality::Major | Quality::Minor);
    if is_tonic
        && is_triad
        && bass == key.tonic + 1
        && let Some(leading_tone) = leading_tone_over_bass(key, slices, index)
    {
        let under = bass_under(bass, slices, index, leading_tone);
        return found(Sign::TonicSixFour, HeardNotes::found(under.chain([leading_tone])));
    }
    if is_tonic && previous.is_some_and(|p| is_dominant_of(p.chord, key)) {
        return found(Sign::TonicAfterDominant, nothing);
    }
    if diatonic_new
        && is_diatonic_chord(chord, held)
        && let Some(accidental) = accidental_ahead(held, key, slices, index)
    {
        return found(Sign::CommonChordBeforeAccidental, HeardNotes::found([accidental].into_iter()));
    }
    match key_of_augmented_sixth(chord) == Some(key) {
        true => found(Sign::AugmentedSixth, nothing),
        false => Err(NoSign::NoneOf),
    }
}

/// Reports whether a chord diatonic in the new key functions more naturally there than in the key held: the key
/// held reads it only as applied to the new key's tonic, or only as borrowed from the new key where the two are
/// parallel; or, where the key held has no reading of it at all, as in a direct modulation, the chord is the new
/// key's tonic or dominant, as a phrase begins in a new key (Kostka, Payne and Almén 2023, pp. 322–323).
fn points_from(chord: Chord, held: Key, new: Key) -> bool {
    let readings = interpret(held, chord);
    let toward = |function: &crate::engine::model::Function| match function.category {
        Category::Diatonic => false,
        Category::Applied => function.tonicized.is_some_and(|target| target.tonic == new.tonic),
        Category::Mixture => held.tonic == new.tonic,
        Category::Chromatic => false,
    };
    readings.is_empty() && is_opening_chord(chord, new)
        || readings.iter().any(toward) && !readings.iter().any(|f| f.category == Category::Diatonic)
}

/// Reports whether the vocabulary reads the chord as a diatonic chord of the key.
pub fn is_diatonic_chord(chord: Chord, key: Key) -> bool {
    reads_as_diatonic(key, chord)
}

/// Reports whether the chord is a dominant of the key: a major triad or dominant seventh on its fifth degree,
/// or a diminished triad or seventh chord on its leading tone.
pub fn is_dominant_of(chord: Chord, key: Key) -> bool {
    match chord.quality {
        Quality::Major | Quality::DominantSeventh => chord.root == key.tonic + 1,
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
            chord.root == key.tonic + 5
        }
        _ => false,
    }
}

/// Reports whether every member of the chord outside the key held's scale sounds from the slice up to the
/// look-ahead (`foreign_members_heard`).
pub fn sounds_foreign_members(chord: Chord, held: Key, slices: &[Slice], index: usize) -> bool {
    foreign_members_heard(chord, held, slices, index).is_some()
}

/// Returns a note for every member of the chord outside the key held's scale, each where it first sounds from the slice up
/// to the look-ahead, or `None` where one doesn't: the accidental that marks the point of modulation is heard, not only
/// named by a chord.
pub fn foreign_members_heard(chord: Chord, held: Key, slices: &[Slice], index: usize) -> Option<HeardNotes> {
    let end = slices.get(index).map(|slice| slice.start + LOOK_AHEAD)?;
    let heard = |member| {
        let ahead = (index..slices.len()).take_while(|&at| slices[at].start < end);
        HeardNote::first(slices, ahead, member)
    };
    foreign_members(chord, held, heard).ok()
}

/// Returns the note that `heard` finds for every member of the chord outside the key held's scale, or the first member for
/// which it finds none.
fn foreign_members(
    chord: Chord,
    held: Key,
    heard: impl Fn(Tpc) -> Option<HeardNote>,
) -> Result<HeardNotes, Tpc> {
    HeardNotes::all(chord.members().filter(|&member| !held.is_scale_tone(member)), heard)
}

/// The notes that sound from a slice up to the look-ahead, the first of each spelling, found once when first needed.
#[derive(Default)]
pub struct NotesAhead {
    heard: OnceLock<Vec<HeardNote>>,
}

impl NotesAhead {
    /// Returns the first note of the spelling heard from slice `index` up to the look-ahead.
    fn first(&self, slices: &[Slice], index: usize, tpc: Tpc) -> Option<HeardNote> {
        let heard = self.heard.get_or_init(|| {
            let end = slices.get(index).map_or(0.0, |slice| slice.start + LOOK_AHEAD);
            let ahead = (index..slices.len()).take_while(|&at| slices[at].start < end);
            let places = ahead.flat_map(|at| (0..slices[at].notes.len()).map(move |place| (at, place)));
            let mut heard: Vec<HeardNote> = places.map(|place| HeardNote::at(slices, place)).collect();
            heard.sort_by_key(|note| note.tpc());
            heard.dedup_by_key(|note| note.tpc());
            heard
        });
        heard.iter().copied().find(|note| note.tpc() == tpc)
    }
}

/// Reports whether the key's leading tone sounds over its fifth degree in the bass before the bass moves: the six-four
/// resolves "to a root-position V chord" (Kostka, Payne and Almén 2023, p. 135), over the bass it stands on.
pub fn resolves_to_dominant(key: Key, slices: &[Slice], index: usize) -> bool {
    leading_tone_over_bass(key, slices, index).is_some()
}

/// Returns the leading tone by which the key's six-four resolves (`resolves_to_dominant`), where it is first heard.
pub fn leading_tone_over_bass(key: Key, slices: &[Slice], index: usize) -> Option<HeardNote> {
    HeardNote::first(slices, slices_over_bass(key.tonic + 1, slices, index), key.tonic + 5)
}

/// Returns the notes by which the bass of a six-four heard at slice `index` stays under it: the last with that bass by then, and
/// the one beside the leading tone by which it resolves, where that is another.
pub fn bass_under(
    bass: Tpc,
    slices: &[Slice],
    index: usize,
    leading_tone: HeardNote,
) -> impl Iterator<Item = HeardNote> + '_ {
    let is_bass = move |at: &usize| slices[*at].bass().is_some_and(|low| low.tpc == bass);
    let last = (0..=index).rev().find(is_bass);
    let beside = Some(leading_tone.slice()).filter(|at| is_bass(at) && Some(*at) != last);
    [last, beside].into_iter().flatten().filter_map(move |at| HeardNote::lowest(slices, at))
}

/// Returns the slices from `index` on over the bass `bass`, held or struck again, across rests: up to the first whose
/// lowest note is another within a leap of it. A lowest note farther above belongs to an inner voice (`memory::bass`).
pub fn slices_over_bass(bass: Tpc, slices: &[Slice], index: usize) -> impl Iterator<Item = usize> + '_ {
    let last = index.min(slices.len().saturating_sub(1));
    let on_bass = |at: usize| slices.get(at).and_then(Slice::bass).filter(|low| low.tpc == bass);
    let held = (0..=last).rev().find_map(on_bass).map(|low| low.midi);
    let moves = move |low: &SliceNote| {
        low.tpc != bass && held.is_none_or(|held| low.midi - held <= LEAP.default as i32)
    };
    (index..slices.len()).take_while(move |&at| {
        examined(at);
        !slices[at].bass().is_some_and(moves)
    })
}

/// Reports whether a note in the new key's scale and outside the old key's sounds from the slice up to the
/// look-ahead.
pub fn has_accidental_ahead(old: Key, new: Key, slices: &[Slice], index: usize) -> bool {
    accidental_ahead(old, new, slices, index).is_some()
}

/// Returns the first note in the new key's scale and outside the old key's from the slice up to the look-ahead.
pub fn accidental_ahead(old: Key, new: Key, slices: &[Slice], index: usize) -> Option<HeardNote> {
    let end = slices.get(index).map(|slice| slice.start + LOOK_AHEAD)?;
    let is_new = |note: &SliceNote| new.is_scale_tone(note.tpc) && !old.is_scale_tone(note.tpc);
    let mut ahead = (index..slices.len()).take_while(|&at| slices[at].start < end);
    ahead.find_map(|at| HeardNote::find(slices, at, is_new))
}

/// Reports whether a piece may open on the chord in the key: as its tonic triad, or as its dominant.
pub fn is_opening_chord(chord: Chord, key: Key) -> bool {
    (chord.root == key.tonic || is_dominant_of(chord, key)) && is_diatonic_chord(chord, key)
}

/// Reports whether a chord heard in the key held shows that the music has gone on in the key before it: the area
/// was entered from that key and nothing has yet borne it out (a chord the key before lacks, a cadence or a
/// resolved six-four), and the chord is a diatonic chord of the key before but not of the key held. A common chord
/// "does not signal the modulation but just smooths it out", and followed by the old key it was no modulation
/// (Kostka, Payne and Almén 2023, p. 304, Example 18-5).
pub fn returns_to_key_before(held: &KeyHeld, next: &Reading) -> bool {
    let Some(before) = held.before else { return false };
    next.function.key == held.key && !is_borne_out(held) && goes_on_in(before, next)
}

/// Reports whether the key held is borne out, so that a chord of the key before no longer returns to it: a chord
/// the key before lacks has sounded, the tonic has arrived on a strong beat after its dominant, or a cadential
/// six-four has resolved.
pub fn is_borne_out(held: &KeyHeld) -> bool {
    held.own_chord_heard || held.tonic_arrival.is_some_and(|l| l >= STRONG_BEAT) || held.six_four.is_some()
}

/// Reports whether a chord read in its key is a diatonic chord of `before` but not of its own key.
pub fn goes_on_in(before: Key, next: &Reading) -> bool {
    is_diatonic_chord(next.chord, before) && !is_diatonic_chord(next.chord, next.function.key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::Function;
    use crate::engine::test_layers::slice_of;
    use crate::pitch::tpc_from_name;

    fn key(tonic: &str, mode: &str) -> Key {
        Key::parse(tonic, mode).unwrap()
    }

    fn chord(root: &str, quality: Quality) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), quality)
    }

    fn diatonic(chord: Chord, key: Key) -> Reading {
        Reading { chord, function: Function::diatonic(key) }
    }

    /// The sign for a reading after a history holding C major whose last chord was `previous`, over the chord's
    /// root, on a slice sounding `notes`.
    fn sign_after_c(previous: Option<Reading>, next: Reading, notes: &[(&str, i32)]) -> Option<Sign> {
        let slices = [slice_of(0.0, notes)];
        sign_of(Some(key("C", "major")), previous, (&next, next.chord.root), (&slices, 0))
    }

    #[test]
    fn a_secondary_leading_tone_chord_heard_as_vii_in_the_new_key_points_to_it() {
        // F#° is vii° in G but only vii°/V in C (Kostka, Payne and Almén 2023, p. 304).
        let reading = diatonic(chord("F#", Quality::Diminished), key("G", "major"));
        let notes = [("F#", 54), ("A", 57), ("C", 60)];
        assert_eq!(sign_after_c(None, reading, &notes), Some(Sign::PointOfModulation));
    }

    #[test]
    fn a_common_chord_with_nothing_of_the_new_key_ahead_brings_no_key() {
        let reading = diatonic(chord("A", Quality::Minor), key("G", "major"));
        assert_eq!(sign_after_c(None, reading, &[("A", 57), ("C", 60), ("E", 64)]), None);
    }

    #[test]
    fn a_common_chord_with_the_new_keys_accidental_ahead_brings_it() {
        let reading = diatonic(chord("A", Quality::Minor), key("G", "major"));
        let notes = [("A", 57), ("C", 60), ("E", 64), ("F#", 66)];
        assert_eq!(sign_after_c(None, reading, &notes), Some(Sign::CommonChordBeforeAccidental));
    }

    #[test]
    fn the_subdominant_after_the_tonic_brings_its_key() {
        let previous = diatonic(chord("C", Quality::Major), key("C", "major"));
        let reading = diatonic(chord("F", Quality::Major), key("F", "major"));
        assert_eq!(
            sign_after_c(Some(previous), reading, &[("F", 53), ("A", 57), ("C", 60)]),
            Some(Sign::TonicAfterDominant)
        );
    }

    #[test]
    fn a_tonic_after_its_applied_dominant_brings_its_key() {
        let applied = Function {
            key: key("C", "major"),
            tonicized: Some(key("G", "major")),
            category: Category::Applied,
        };
        let previous = Reading { chord: chord("D", Quality::DominantSeventh), function: applied };
        let reading = diatonic(chord("G", Quality::Major), key("G", "major"));
        let notes = [("G", 55), ("B", 59), ("D", 62)];
        assert_eq!(sign_after_c(Some(previous), reading, &notes), Some(Sign::TonicAfterDominant));
    }

    #[test]
    fn a_chord_named_with_an_accidental_that_does_not_sound_brings_no_key() {
        let reading = diatonic(chord("F#", Quality::Diminished), key("G", "major"));
        assert_eq!(sign_after_c(None, reading, &[("A", 57), ("C", 60)]), None);
    }

    /// The six-four of G over D, then the bars given.
    fn resolves(after: &[&[(&str, i32)]]) -> bool {
        let six_four: &[(&str, i32)] = &[("D", 50), ("G", 67), ("B", 71)];
        let bars = std::iter::once(&six_four).chain(after).enumerate();
        let slices: Vec<Slice> = bars.map(|(at, notes)| slice_of(4.0 * at as f64, notes)).collect();
        resolves_to_dominant(key("G", "major"), &slices, 0)
    }

    #[test]
    fn a_six_four_resolves_over_its_bass_however_late() {
        assert!(resolves(&[&[("D", 50), ("G", 67)], &[("D", 50), ("F#", 66), ("A", 69)]]));
    }

    #[test]
    fn a_six_four_whose_bass_moves_first_does_not_resolve() {
        assert!(!resolves(&[&[("C", 48), ("E", 64)], &[("D", 50), ("F#", 66), ("A", 69)]]));
    }

    #[test]
    fn an_inner_voice_far_above_does_not_move_the_bass() {
        assert!(resolves(&[&[("G", 67), ("B", 71)], &[("D", 50), ("F#", 66), ("A", 69)]]));
    }

    #[test]
    fn an_augmented_sixth_brings_in_the_key_whose_dominant_it_leads_to() {
        // F♯–A♭–C–E♭ is the German sixth of C minor, and no chord of E major.
        let chromatic = Function { key: key("C", "minor"), tonicized: None, category: Category::Chromatic };
        let reading = Reading { chord: chord("F#", Quality::GermanSixth), function: chromatic };
        let slices = [slice_of(0.0, &[("Ab", 44), ("C", 60), ("Eb", 63), ("F#", 66)])];
        let sign = sign_of(Some(key("E", "major")), None, (&reading, reading.chord.root), (&slices, 0));
        assert_eq!(sign, Some(Sign::AugmentedSixth));
    }
}
