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
//! - **the new key's tonic after its dominant**: the chord is the new key's tonic and follows a dominant of it,
//!   heard as applied to it in the key held or standing on another root than the key held's tonic, as the
//!   subtonic of a minor key stands as the dominant of its relative major (p. 305): the line between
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
use crate::rules::chord::nonchord_tone::NoteLine;
use crate::rules::function::vocabulary::{interpret, reads_as_diatonic};
use crate::rules::key::in_play::key_of_augmented_sixth;
use crate::score::lines::onset_index;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, QUALITIES, Quality};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;
use std::sync::OnceLock;

/// How far past the slice it judges a rule may hear, in quarter notes.
pub const LOOK_AHEAD: f64 = 2.0;
/// The weakest metric level of a cadence's arrival that bears an area out (3 = mid-measure in duple meters).
const STRONG_BEAT: u8 = 3;

/// Why a key is in play for a reading opening on a slice, or `None` where nothing points to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// A test that `sign_of` makes for a sign of a new key, in the order it makes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SignTest {
    /// No key is held yet: whether the chord is the key's tonic or dominant.
    Opening,
    /// Whether the chord's notes foreign to the key held all sound by the look-ahead.
    ForeignSounds,
    /// Whether the chord functions as a diatonic chord in the new key and not in the key held.
    PointOfModulation,
    /// Whether the chord is the new key's tonic six-four, resolving over its bass to the dominant.
    TonicSixFour,
    /// Whether the chord is the new key's tonic after a dominant of it.
    TonicAfterDominant,
    /// Whether the chord is common to both keys, with a note of the new key foreign to the old within the
    /// look-ahead.
    CommonChordBeforeAccidental,
    /// Whether the chord is an augmented sixth leading to the new key's dominant.
    AugmentedSixth,
}

/// What hears the tests `sign_found` makes, each with whether it passed. `ON` is false where nothing hears them,
/// so that `sign_of` makes no call.
pub trait SignChecks {
    const ON: bool;
    fn checked(&mut self, test: SignTest, passed: bool);
}

/// Hears nothing: the tests of `sign_of`.
pub struct Unheard;

impl SignChecks for Unheard {
    const ON: bool = false;
    fn checked(&mut self, _: SignTest, _: bool) {}
}

/// Collects the tests made, in order, for the trace of `harmo explain --trace`.
impl SignChecks for Vec<(SignTest, bool)> {
    const ON: bool = true;
    fn checked(&mut self, test: SignTest, passed: bool) {
        self.push((test, passed));
    }
}

/// Returns the sign that brings `next`'s key into play after a history holding `held` (none at the start of
/// the piece) whose last segment is read as `previous`, over `bass`, on slice `index`.
pub fn sign_of(
    held: Option<Key>,
    previous: Option<Reading>,
    next: (&Reading, Tpc),
    (slices, index): (&[Slice], usize),
) -> Option<Sign> {
    sign_of_heard(held, previous, next, (slices, index, &NotesAhead::default()))
}

/// Returns what `sign_of` returns, reading the notes ahead of the slice from `ahead`, which must have been read at
/// this slice only, so that the tests made at one slice follow each line once.
pub fn sign_of_heard(
    held: Option<Key>,
    previous: Option<Reading>,
    next: (&Reading, Tpc),
    heard: (&[Slice], usize, &NotesAhead),
) -> Option<Sign> {
    sign_tested(held, previous, next, heard, &mut Unheard)
}

/// Returns what `sign_of` returns, telling `checks` each test it makes and whether it passed.
pub fn sign_found<R: SignChecks>(
    held: Option<Key>,
    previous: Option<Reading>,
    next: (&Reading, Tpc),
    (slices, index): (&[Slice], usize),
    checks: &mut R,
) -> Option<Sign> {
    sign_tested(held, previous, next, (slices, index, &NotesAhead::default()), checks)
}

fn sign_tested<R: SignChecks>(
    held: Option<Key>,
    previous: Option<Reading>,
    (next, bass): (&Reading, Tpc),
    (slices, index, ahead): (&[Slice], usize, &NotesAhead),
    checks: &mut R,
) -> Option<Sign> {
    let mut check = |test: SignTest, passed: bool| {
        if R::ON {
            checks.checked(test, passed);
        }
        passed
    };
    let (chord, key) = (next.chord, next.function.key);
    let Some(held) = held else {
        return check(SignTest::Opening, is_opening_chord(chord, key)).then_some(Sign::Opening);
    };
    if key == held {
        return Some(Sign::Held);
    }
    if !check(SignTest::ForeignSounds, sounds_foreign_members_ahead(chord, held, (slices, index), ahead)) {
        return None;
    }
    let diatonic_new = is_diatonic_chord(chord, key);
    let diatonic_old = is_diatonic_chord(chord, held);
    if check(SignTest::PointOfModulation, diatonic_new && points_from(chord, held, key)) {
        return Some(Sign::PointOfModulation);
    }
    let is_tonic = chord.root == key.tonic && next.function.tonicized.is_none() && diatonic_new;
    let is_triad = matches!(chord.quality, Quality::Major | Quality::Minor);
    let six_four =
        || is_tonic && is_triad && bass == key.tonic + 1 && resolves_to_dominant(key, slices, index);
    if check(SignTest::TonicSixFour, six_four()) {
        return Some(Sign::TonicSixFour);
    }
    let after_dominant =
        is_tonic && previous.is_some_and(|p| tonicizes(p, key) || is_dominant_off_tonic(p.chord, held, key));
    if check(SignTest::TonicAfterDominant, after_dominant) {
        return Some(Sign::TonicAfterDominant);
    }
    let common = diatonic_new && diatonic_old && has_accidental_ahead(held, key, slices, index);
    if check(SignTest::CommonChordBeforeAccidental, common) {
        return Some(Sign::CommonChordBeforeAccidental);
    }
    let augmented_sixth = key_of_augmented_sixth(chord) == Some(key);
    check(SignTest::AugmentedSixth, augmented_sixth).then_some(Sign::AugmentedSixth)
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

/// Reports whether the segment was heard as a dominant applied to the key's tonic, in the key held then.
fn tonicizes(reading: Reading, key: Key) -> bool {
    let target = reading.function.tonicized.is_some_and(|target| target.tonic == key.tonic);
    target && is_dominant_of(reading.chord, key)
}

/// Reports whether the chord is a dominant of the new key on another root than the key held's tonic, as the
/// subtonic triad of a minor key is the dominant of its relative major; a tonic followed by its subdominant is no
/// sign of the subdominant's key.
fn is_dominant_off_tonic(chord: Chord, held: Key, key: Key) -> bool {
    chord.root != held.tonic && is_dominant_of(chord, key)
}

/// Reports whether the chord is a dominant of the key: a major triad or dominant seventh on its fifth degree,
/// or a diminished triad or seventh chord on its leading tone.
fn is_dominant_of(chord: Chord, key: Key) -> bool {
    match chord.quality {
        Quality::Major | Quality::DominantSeventh => chord.root == key.tonic + 1,
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
            chord.root == key.tonic + 5
        }
        _ => false,
    }
}

/// Reports whether every member of the chord outside the key held's scale sounds from the slice up to the
/// look-ahead: the accidental that marks the point of modulation is heard, not only named by a chord.
pub fn sounds_foreign_members(chord: Chord, held: Key, slices: &[Slice], index: usize) -> bool {
    let Some(end) = slices.get(index).map(|slice| slice.start + LOOK_AHEAD) else { return false };
    let mut foreign = chord.members().filter(|&member| !held.is_scale_tone(member)).peekable();
    if foreign.peek().is_none() {
        return true;
    }
    let ahead = (index..slices.len()).take_while(|&at| slices[at].start < end);
    let heard = ahead.flat_map(|at| slices[at].notes.iter().map(move |note| NoteAhead::new(at, *note)));
    foreign.all(|member| {
        let mut spelled = heard.clone().filter(|ahead| ahead.note.tpc == member);
        spelled.any(|ahead| !is_ornament(chord, held, slices, &ahead))
    })
}

/// Returns what `sounds_foreign_members` returns, reading the notes ahead of the slice from `ahead`.
fn sounds_foreign_members_ahead(
    chord: Chord,
    held: Key,
    (slices, index): (&[Slice], usize),
    ahead: &NotesAhead,
) -> bool {
    if slices.get(index).is_none() {
        return false;
    }
    let mut foreign = chord.members().filter(|&member| !held.is_scale_tone(member)).peekable();
    if foreign.peek().is_none() {
        return true;
    }
    let counts = |note: &NoteAhead| !is_ornament(chord, held, slices, note);
    foreign.all(|member| ahead.spelled(slices, index, member).iter().any(counts))
}

/// The notes that sound from a slice up to the look-ahead, by spelling, found once when first needed, each with
/// what its line makes of it, found once when first asked.
#[derive(Default)]
pub struct NotesAhead {
    heard: OnceLock<Vec<NoteAhead>>,
}

/// A note heard within the look-ahead: the slice where it sounds, the note, whether its line makes it a chromatic
/// passing or neighbor tone, and, where its line returns to the note it came from, what sounds beside it until then.
struct NoteAhead {
    at: usize,
    note: SliceNote,
    chromatic: OnceLock<bool>,
    decorated: OnceLock<Option<Vec<Tone>>>,
}

/// A note spelled `tpc` that sounds beside an ornament, and whether its line also returns to the note it came from.
#[derive(PartialEq)]
struct Tone {
    tpc: Tpc,
    returns: bool,
}

impl NoteAhead {
    fn new(at: usize, note: SliceNote) -> NoteAhead {
        NoteAhead { at, note, chromatic: OnceLock::new(), decorated: OnceLock::new() }
    }
}

impl NotesAhead {
    /// Returns the notes spelled `tpc` heard from slice `index` up to the look-ahead.
    fn spelled(&self, slices: &[Slice], index: usize, tpc: Tpc) -> &[NoteAhead] {
        let heard = self.heard.get_or_init(|| {
            let end = slices[index].start + LOOK_AHEAD;
            let ahead = (index..slices.len()).take_while(|&at| slices[at].start < end);
            let heard = ahead.flat_map(|at| slices[at].notes.iter().map(move |note| (at, *note)));
            let mut heard: Vec<NoteAhead> = heard.map(|(at, note)| NoteAhead::new(at, note)).collect();
            heard.sort_by_key(|ahead| ahead.note.tpc);
            heard
        });
        let first = heard.partition_point(|ahead| ahead.note.tpc < tpc);
        let past = heard.partition_point(|ahead| ahead.note.tpc <= tpc);
        &heard[first..past]
    }
}

fn trial() -> u8 {
    static T: OnceLock<u8> = OnceLock::new();
    *T.get_or_init(|| std::env::var("TRIAL").ok().and_then(|t| t.parse().ok()).unwrap_or(0))
}

/// Reports whether a note foreign to the key held is an ornament and no accidental of the chord.
fn is_ornament(chord: Chord, held: Key, slices: &[Slice], ahead: &NoteAhead) -> bool {
    let (at, note) = (ahead.at, &ahead.note);
    let bare = is_bare(chord, &slices[at], note);
    let decorated = || ahead.decorated.get_or_init(|| decorated_by(slices, (at, note))).as_ref();
    if bare && *ahead.chromatic.get_or_init(|| is_chromatic_line_tone(slices, (at, note))) {
        return true;
    }
    let one = |shown| decorated().is_some_and(|tones| belong_to_one_chord(tones, held, shown));
    match trial() {
        0 => false,
        1 => bare && decorated().is_some(),
        2 => bare && one(false),
        3 => bare && one(true),
        4 => bare && decorated().is_some() || one(true),
        5 => bare && one(false) || one(true),
        6 => one(false),
        _ => bare && decorated().is_some() || one(false),
    }
}

/// Reports whether no other member of the chord sounds beside a note in its slice.
fn is_bare(chord: Chord, slice: &Slice, note: &SliceNote) -> bool {
    let other_member =
        |other: &SliceNote| other.tpc != note.tpc && chord.member_index_enharmonic(other.tpc).is_some();
    !slice.notes.iter().any(other_member)
}

/// Returns the notes that sound beside a note from the note before it in its line until the line has returned to that
/// same note; `None` where the line doesn't return.
fn decorated_by(slices: &[Slice], (at, note): (usize, &SliceNote)) -> Option<Vec<Tone>> {
    let returned = returns_at(slices, at, note)?;
    let mut tones = Vec::new();
    for (slice, other) in (onset_index(slices, at, note) - 1..=returned)
        .flat_map(|slice| slices[slice].notes.iter().map(move |other| (slice, other)))
    {
        let tone = Tone { tpc: other.tpc, returns: returns_at(slices, slice, other).is_some() };
        if !tones.contains(&tone) {
            tones.push(tone);
        }
    }
    Some(tones)
}

/// Returns the slice at which a note's line returns to the note it came from by step, if it does.
fn returns_at(slices: &[Slice], at: usize, note: &SliceNote) -> Option<usize> {
    let (line, left) = NoteLine::until_it_moves(slices, at, note);
    examined(left);
    line.returns_by_step().then_some(left)
}

/// Reports whether one chord of the key holds all the tones, leaving out the notes foreign to the key whose lines return.
fn belong_to_one_chord(tones: &[Tone], key: Key, shown: bool) -> bool {
    let left =
        || tones.iter().filter(|tone| !tone.returns || key.is_scale_tone(tone.tpc)).map(|tone| tone.tpc);
    let holds = |chord: Chord| {
        left().all(|tpc| chord.member_index(tpc).is_some())
            && (!shown || chord.members().take(2).all(|member| left().any(|tpc| tpc == member)))
    };
    let on = |root: Tpc| QUALITIES.iter().map(move |&quality| Chord::new(root, quality));
    left().next().is_some_and(|_| {
        (-6..=12)
            .flat_map(|degree| on(key.tonic + degree))
            .any(|chord| is_diatonic(chord, key) && holds(chord))
    })
}

/// Reports whether a note is a chromatic passing or neighbor tone in its line, heard until the line leaves the note,
/// however long that takes: such tones are told apart "according to the ways in which they are approached and left"
/// (Kostka, Payne and Almén 2023, p. 186).
fn is_chromatic_line_tone(slices: &[Slice], (at, note): (usize, &SliceNote)) -> bool {
    let (line, left) = NoteLine::until_it_moves(slices, at, note);
    examined(left);
    line.is_chromatic_tone()
}

/// Reports whether the key's leading tone sounds over its fifth degree in the bass before the bass moves: the six-four
/// resolves "to a root-position V chord" (Kostka, Payne and Almén 2023, p. 135), over the bass it stands on.
pub fn resolves_to_dominant(key: Key, slices: &[Slice], index: usize) -> bool {
    let mut over_bass = slices_over_bass(key.tonic + 1, slices, index);
    over_bass.any(|at| slices[at].notes.iter().any(|note| note.tpc == key.tonic + 5))
}

/// Returns the slices from `index` on over the bass `bass`, held or struck again, across rests: up to the first whose
/// lowest note is another within a leap of it. A lowest note farther above belongs to an inner voice (`memory::bass`).
fn slices_over_bass(bass: Tpc, slices: &[Slice], index: usize) -> impl Iterator<Item = usize> + '_ {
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
    let Some(end) = slices.get(index).map(|slice| slice.start + LOOK_AHEAD) else { return false };
    slices[index..]
        .iter()
        .take_while(|slice| slice.start < end)
        .flat_map(|slice| &slice.notes)
        .any(|note| new.is_scale_tone(note.tpc) && !old.is_scale_tone(note.tpc))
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
    fn the_subdominant_after_the_tonic_brings_no_key() {
        let previous = diatonic(chord("C", Quality::Major), key("C", "major"));
        let reading = diatonic(chord("F", Quality::Major), key("F", "major"));
        assert_eq!(sign_after_c(Some(previous), reading, &[("F", 53), ("A", 57), ("C", 60)]), None);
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
