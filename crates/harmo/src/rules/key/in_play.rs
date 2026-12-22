//! The events that bring another key into play beside the key held, confirm it, and end its span, in the search (docs/design/listener-state.md, "Another key in play").
//!
//! Each event is read from the chords and notes alone, not from how a history names them, so that a history that
//! hears a span as a modulation to X and one that hears it as a tonicization of X within K hold the same keys.
//! Keys with the same tonic count as one key in play: a parallel key is a change of mode, not a modulation
//! (Kostka, Payne and Almén 2023, p. 300).
//!
//! - **X comes into play** at a sign of it: an applied chord, which brings in "the chord being tonicized" as a
//!   local tonic (p. 256), as F♯° "serves as a vii°6 in G but only as a secondary leading-tone chord in C" at the
//!   point of modulation (p. 304); a dominant of X foreign to the key held, which that key does not read as
//!   applied or borrowed, as C7 leads from G major to F (p. 303, Example 18-3b); a tonic six-four in X resolving to X's dominant (pp. 299, 304); X's tonic after
//!   its dominant where the key held has that dominant, as the subtonic of a minor key is the dominant of its
//!   relative major, which has no accidental to mark it (Burstein and Straus 2016, p. 380); and a direct
//!   modulation at the start of a phrase (Kostka, Payne and Almén 2023, pp. 322–323).
//! - **A cadence in X confirms it**: a modulation's new tonic is "confirmed as such by cadential function"
//!   (Caplin 2024, p. 588).
//! - **X's span ends** where the music goes on in K: a passage that "continues ... in the key of D and ends with an
//!   authentic cadence in that key" tonicized B minor (Kostka, Payne and Almén 2023, p. 256), and a common chord
//!   followed "by a cadence in C" was no modulation (p. 304). The music goes on in K at a chord K has and X lacks,
//!   its foreign notes heard, as "the seventh added to the B♭ harmony" signals the return to E♭ (Caplin 2024,
//!   p. 121); at K's tonic after its dominant, the sign by which any key comes in; or at a cadence in K.

use crate::engine::model::Category;
use crate::pitch::Tpc;
use crate::rules::function::vocabulary::interpret;
use crate::rules::key::mode::{major_third_pending, third_raised};
use crate::rules::key::sign::{resolves_to_dominant, sounds_foreign_members};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};

/// The weakest metric level at which a cadence's tonic arrives, as `rules::key::sign` takes it.
const STRONG_BEAT: u8 = 3;

/// What a chord leads a listener to expect as a dominant: the tonic it points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Lead {
    pub goal: Tpc,
    /// The dominant's root.
    pub root: Tpc,
    /// Whether it is a major triad or dominant seventh in root position, which a tonic in root position would
    /// complete as an authentic cadence.
    pub cadential: bool,
    /// Whether it is a major triad, which may also be heard as a tonic.
    pub triad: bool,
    /// The dominant's quality, while it is the chord heard last; the dominant awaited keeps only `diatonic`.
    pub quality: Option<Quality>,
    /// Whether the dominant awaited is diatonic in the key established as its goal may begin.
    pub diatonic: bool,
}

impl Lead {
    /// Returns the dominant as a chord begins that may be its goal, with the keys in play `play`, keeping what the
    /// events of the new chord read: the goal, the root, whether it is cadential, whether it is diatonic in the key
    /// established, and whether it is a major triad while the opening reading is unsettled. Its quality and
    /// inversion are read by no event once the chord is heard (principle 5, decision 2).
    pub fn awaited(self, established: Key, opening: bool) -> Lead {
        let diatonic =
            self.quality.is_some_and(|quality| is_diatonic(Chord { root: self.root, quality }, established));
        Lead { quality: None, diatonic, triad: self.triad && opening, ..self }
    }
}

/// A chord heard from a slice, over a bass.
#[derive(Clone, Copy)]
pub struct Heard<'a> {
    pub chord: Chord,
    /// Bit i is set once chord member i (root, third, fifth, seventh) has sounded.
    pub members: u8,
    pub bass: Tpc,
    pub slices: &'a [Slice],
    /// The slice the chord begins on.
    pub index: usize,
}

/// Returns what a chord leads to as a dominant, once the members that make it one have sounded: a major triad or
/// dominant seventh, its root and third heard, leads to the tonic a fifth below; a diminished triad or seventh chord,
/// its root, third and diminished fifth or seventh heard, to the tonic its root leads to.
pub fn lead_of(chord: Chord, bass: Tpc, members: u8) -> Option<Lead> {
    let heard = |index: usize| members & (1 << index) != 0;
    let (goal, shown) = match chord.quality {
        Quality::Major | Quality::DominantSeventh => (chord.root - 1, heard(0) && heard(1)),
        Quality::Diminished | Quality::HalfDiminishedSeventh => (chord.root - 5, members & 0b111 == 0b111),
        Quality::DiminishedSeventh => (chord.root - 5, heard(0) && heard(1) && (heard(2) || heard(3))),
        _ => return None,
    };
    let fifth = matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let (cadential, triad) = (fifth && bass == chord.root, chord.quality == Quality::Major);
    shown.then_some(Lead {
        goal,
        root: chord.root,
        cadential,
        triad,
        quality: Some(chord.quality),
        diatonic: false,
    })
}

/// The sign by which a key comes into play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    Applied,
    /// The key a dominant leads to, foreign to the key held, which reads it neither as applied nor as borrowed.
    ForeignDominant,
    TonicSixFour,
    TonicAfterDominant,
    Direct,
    /// The major key on a minor key's lowered seventh, at its leading tone, the minor key's raised sixth.
    Subtonic,
    /// The key whose dominant an augmented sixth chord leads to.
    AugmentedSixth,
}

/// Returns the key that a sign brings into play beside `held` and `local`, with the sign, if one does.
pub fn sign_of_new_key(
    held: Key,
    local: Option<Key>,
    lead: Option<Lead>,
    heard: &Heard,
) -> Option<(Key, Sign)> {
    let is_new = |key: Key| key.tonic != held.tonic && local.is_none_or(|local| local.tonic != key.tonic);
    let signs = [
        (applied_goal(held, local, heard), Sign::Applied),
        (foreign_dominant(held, local, heard), Sign::ForeignDominant),
        (tonic_six_four(held, heard), Sign::TonicSixFour),
        (tonic_after_dominant(held, local, lead, heard), Sign::TonicAfterDominant),
        (direct(held, heard), Sign::Direct),
        (subtonic(held, local, lead, heard), Sign::Subtonic),
        (augmented_sixth(held, heard), Sign::AugmentedSixth),
    ];
    signs.into_iter().find_map(|(key, sign)| key.filter(|&key| is_new(key)).map(|key| (key, sign)))
}

/// Returns the key an applied chord tonicizes, where the key held reads the chord only as applied to that one key
/// and its notes foreign to the key held sound. The mode is the key held's triad on that degree until the goal
/// sounds (`settle_mode`).
fn applied_goal(held: Key, local: Option<Key>, heard: &Heard) -> Option<Key> {
    if !is_foreign(held, local, heard) {
        return None;
    }
    let readings = interpret(held, heard.chord);
    let mut goals = readings.iter().filter(|f| f.category == Category::Applied).filter_map(|f| f.tonicized);
    let goal = goals.next()?;
    goals.all(|other| other.tonic == goal.tonic).then_some(goal)
}

/// Reports whether the chord belongs to neither the key held nor the local tonic, and its notes foreign to the key
/// held sound.
fn is_foreign(held: Key, local: Option<Key>, heard: &Heard) -> bool {
    let of_local = local.is_some_and(|local| is_diatonic(heard.chord, local));
    !is_diatonic(heard.chord, held)
        && !of_local
        && sounds_foreign_members(heard.chord, held, heard.slices, heard.index)
}

/// Reports whether the notes sounding in the slice state the dominant whole and nothing else: its root, third and
/// seventh, and the diminished fifth of a leading-tone chord, with no note outside it. A dominant that is only
/// implied, or that passing notes outline, announces no new key, as a sign settles the opening only where the notes
/// sounding state its tonic (docs/design/listener-state.md, "The key at the opening").
fn states_whole(heard: &Heard) -> bool {
    let Some(slice) = heard.slices.get(heard.index) else { return false };
    let is_perfect_fifth = |place: usize| place == 2 && heard.chord.quality == Quality::DominantSeventh;
    let sounds = |member: Tpc| slice.notes.iter().any(|note| note.tpc == member);
    let mut needed = heard.chord.members().enumerate().filter(|&(place, _)| !is_perfect_fifth(place));
    needed.all(|(_, member)| sounds(member))
        && slice.notes.iter().all(|note| heard.chord.member_index_enharmonic(note.tpc).is_some())
}

/// Returns the key that a dominant foreign to the key held leads to, where the key held has no reading of it, applied or
/// borrowed:
/// a dominant seventh chord, its root, third and seventh heard, or a leading-tone triad or half-diminished seventh
/// chord. Its "function belongs more closely to a key other than the main key" (Kostka, Payne and Almén 2023, p. 256),
/// and it is "the first chord that seems to be functioning more naturally in the second key than in the first one",
/// the point of modulation (p. 304), as C7 leads from G major to F major, going to vi there (p. 303, Example 18-3b).
/// A chord the key held reads as borrowed is its own: ii° and iiø7 are "frequently used in major" (pp. 357–358).
/// A major triad alone may be heard as a tonic, and a diminished seventh chord "can lead in four directions" (p. 407), so neither
/// is such a sign.
///
/// The mode, which the dominant leaves open, is the one whose signature is closer to that of the key held, since "most
/// modulations in tonal music are between closely related keys" (p. 300), until the tonic sounds (`settle_mode`).
fn foreign_dominant(held: Key, local: Option<Key>, heard: &Heard) -> Option<Key> {
    let is_dominant = match heard.chord.quality {
        Quality::DominantSeventh => heard.members & 0b1011 == 0b1011,
        Quality::Diminished | Quality::HalfDiminishedSeventh => true,
        _ => false,
    };
    let lead = lead_of(heard.chord, heard.bass, heard.members).filter(|_| is_dominant)?;
    if !interpret(held, heard.chord).is_empty() || !is_foreign(held, local, heard) {
        return None;
    }
    if !states_whole(heard) {
        return None;
    }
    let signature = |key: Key| key.tonic - if key.mode == Mode::Minor { 3 } else { 0 };
    let modes = [Mode::Major, Mode::Minor].map(|mode| Key::new(lead.goal, mode));
    modes.into_iter().min_by_key(|&key| (signature(key) - signature(held)).abs())
}

/// Returns the key whose dominant an augmented sixth chord leads to, where the augmented sixth itself, the raised
/// fourth and the lowered sixth, has sounded and the chord's notes foreign to the key held sound.
/// The chord's two tones a half step from the dominant, the minor sixth degree and the raised fourth, approach it
/// from above and below: "the chord being approached is the V chord" (Kostka, Payne and Almén 2023, p. 382), as an
/// applied chord's leading tone leads to its goal (p. 256), and the chord "is frequently used just after a
/// modulation to make it clear to the listener that a modulation has, in fact, occurred" (p. 383); an apparent
/// French sixth "seems to suggest the key of A" (p. 451). Its key is taken as minor, where the sixth degree it
/// holds belongs ("the +6 originated in the minor mode", p. 383), until the key's tonic triad settles its mode
/// (`settle_mode`).
pub fn augmented_sixth(held: Key, heard: &Heard) -> Option<Key> {
    let chord = heard.chord;
    let (raised_fourth, lowered_sixth) = match chord.quality {
        Quality::ItalianSixth | Quality::GermanSixth => (0, 1),
        Quality::FrenchSixth => (1, 2),
        _ => return None,
    };
    let interval_heard =
        heard.members & (1 << raised_fourth | 1 << lowered_sixth) == 1 << raised_fourth | 1 << lowered_sixth;
    if !interval_heard || !sounds_foreign_members(chord, held, heard.slices, heard.index) {
        return None;
    }
    let raised_fourth = chord.members().nth(raised_fourth)?;
    Some(Key::new(raised_fourth - 6, Mode::Minor))
}

/// Returns the key whose tonic triad the chord is, with its fifth in the bass, where the key's dominant follows
/// over that bass within the look-ahead and the key held lacks its leading tone (Kostka, Payne and Almén 2023,
/// p. 304).
fn tonic_six_four(held: Key, heard: &Heard) -> Option<Key> {
    let key = tonic_triad_key(heard)?;
    let foreign_leading_tone = !held.is_scale_tone(key.tonic + 5);
    let resolves = resolves_to_dominant(key, heard.slices, heard.index);
    (heard.bass == key.tonic + 1 && foreign_leading_tone && resolves).then_some(key)
}

/// Returns the key whose tonic triad the chord is, after a dominant of it whose root is the tonic of neither key in
/// play: a tonic followed by its subdominant is no sign of the subdominant's key. A dominant diatonic in the key
/// held is a sign only of the relative major of a minor key held, whose subtonic is its dominant (decision 8):
/// otherwise a chord of the key held that is identical to an applied chord "would usually be analyzed" as that
/// chord, as V/VI in minor is III (Kostka, Payne and Almén 2023, p. 257).
fn tonic_after_dominant(held: Key, local: Option<Key>, lead: Option<Lead>, heard: &Heard) -> Option<Key> {
    let (key, lead) = (tonic_triad_key(heard)?, lead?);
    let off_tonic = lead.root != held.tonic && local.is_none_or(|local| lead.root != local.tonic);
    let diatonic = lead.diatonic;
    let relative = held.mode == Mode::Minor && key == Key::new(held.tonic - 3, Mode::Major);
    (lead.goal == key.tonic && off_tonic && (relative || !diatonic)).then_some(key)
}

/// Returns the key of a direct modulation: at the first slice of a phrase, the tonic triad of a key, its notes
/// foreign to the key held sounding, where the key held has no reading of the chord.
fn direct(held: Key, heard: &Heard) -> Option<Key> {
    let starts_phrase = heard.index > 0
        && heard.slices.get(heard.index).is_some_and(|s| s.phrase != heard.slices[heard.index - 1].phrase);
    let foreign = sounds_foreign_members(heard.chord, held, heard.slices, heard.index)
        && !is_diatonic(heard.chord, held);
    let key = tonic_triad_key(heard)?;
    (starts_phrase && foreign && interpret(held, heard.chord).is_empty()).then_some(key)
}

/// Returns the major key on the lowered seventh of the minor key held or in play, where the notes use the minor
/// key's raised sixth, that key's leading tone, otherwise than the minor key does (docs/design/listener-state.md,
/// "A minor key's scale, as the signs read it"): a raised sixth that moves up by step to the lowered seventh, or the
/// major chord on the fourth degree followed by the major triad on the lowered seventh. "In minor, use the natural
/// minor scale in determining the closely related keys" (Kostka, Payne and Almén 2023, p. 300), and "the most
/// graceful thing for ↑6̂ and ↑7̂ to do is to ascend by step" (p. 55).
fn subtonic(held: Key, local: Option<Key>, lead: Option<Lead>, heard: &Heard) -> Option<Key> {
    let minors = [Some(held), local].into_iter().flatten().filter(|key| key.mode == Mode::Minor);
    minors.map(|minor| (minor, Key::new(minor.tonic - 2, Mode::Major))).find_map(|(minor, key)| {
        let from_subdominant = lead
            .is_some_and(|lead| lead.root == minor.tonic - 1 && lead.goal == key.tonic)
            && tonic_triad_key(heard) == Some(key);
        (from_subdominant || raised_sixth_rises(minor, heard.slices, heard.index)).then_some(key)
    })
}

/// Reports whether, at slice `index`, the minor key's raised sixth moves up by step to its lowered seventh in one
/// line, the sign of the key on the lowered seventh that `subtonic` reads.
pub fn raised_sixth_rises(minor: Key, slices: &[Slice], index: usize) -> bool {
    minor.mode == Mode::Minor && raised_sixth_rises_to(minor.tonic + 3, minor.tonic - 2, slices, index)
}

/// Reports whether a note `to` struck on slice `index` follows `from` a semitone below in its own line.
fn raised_sixth_rises_to(from: Tpc, to: Tpc, slices: &[Slice], index: usize) -> bool {
    let (Some(slice), Some(before)) = (slices.get(index), index.checked_sub(1).and_then(|i| slices.get(i)))
    else {
        return false;
    };
    slice.notes.iter().filter(|note| note.attacked && note.tpc == to).any(|note| {
        before.notes.iter().any(|prior| {
            prior.part == note.part
                && prior.voice == note.voice
                && prior.tpc == from
                && prior.midi + 1 == note.midi
        })
    })
}

/// Reports whether the music goes on in the key held, ending the span of the key in play: a chord the key held has
/// and the key in play lacks, its notes foreign to the key in play sounding, or the key held's tonic after a
/// dominant of it whose root is not the tonic of the key in play.
pub fn goes_on_in(held: Key, local: Key, lead: Option<Lead>, heard: &Heard) -> bool {
    let chord = heard.chord;
    let heard_foreign = sounds_foreign_members(chord, local, heard.slices, heard.index);
    let of_held_alone = is_diatonic(chord, held) && !is_diatonic(chord, local) && heard_foreign;
    let is_tonic = tonic_triad_key(heard).is_some_and(|key| key.tonic == held.tonic);
    let after_dominant = lead.is_some_and(|lead| lead.goal == held.tonic && lead.root != local.tonic);
    of_held_alone || is_tonic && after_dominant
}

/// Returns the key of the authentic cadence that the chord completes: a root-position dominant, then its tonic
/// triad in root position on a strong beat.
pub fn cadence(lead: Option<Lead>, heard: &Heard) -> Option<Key> {
    let (key, lead) = (tonic_triad_key(heard)?, lead.filter(|lead| lead.cadential)?);
    let level = heard.slices.get(heard.index).map_or(0, |slice| slice.metric_level);
    (lead.goal == key.tonic && heard.bass == key.tonic && level >= STRONG_BEAT).then_some(key)
}

/// Returns the key in play with its mode as its tonic triad shows it, once that sounds: the goal heard settles an
/// applied chord's reading. A major tonic triad whose third is raised from the minor third last heard leaves a minor
/// key in play minor, as the Picardy third or V/iv (`picardy_over` says when the major has taken over instead): "the
/// third of a tonic chord is raised" (Burstein and Straus 2016, p. 399).
pub fn settle_mode(local: Key, heard: &Heard) -> Key {
    let picardy = local.mode == Mode::Minor && third_raised(local.tonic, heard.slices, heard.index);
    match triad_mode(local, heard) {
        key if picardy && key.mode == Mode::Major => local,
        key => key,
    }
}

/// Returns the key in play with the mode of its tonic triad, where that sounds, whichever its mode.
pub fn triad_mode(local: Key, heard: &Heard) -> Key {
    tonic_triad_key(heard).filter(|key| key.tonic == local.tonic).unwrap_or(local)
}

/// Returns the minor key in play `local` as the notes up to the chord heard leave it: still minor where its major
/// tonic triad was the Picardy third or V/iv, and major where the major mode has taken over. The raised third in the
/// tonic triad is "the Picardy third", and "the uppercase roman numeral I is enough to indicate the mode mixture"
/// (Kostka, Payne and Almén 2023, p. 357); "the only case in which a chord is 'borrowed' from the major mode for use
/// in minor is the Picardy third" (p. 381); "the only common instance of a borrowed chord within a minor key arises
/// when the third of a tonic chord is raised at the end of a phrase" (Burstein and Straus 2016, p. 399). The same triad going to the minor key's subdominant is V/iv, an applied chord
/// named in the key of the passage (Kostka, Payne and Almén 2023, p. 256). So the key turns major at a chord off
/// its tonic heard while its major third is pending (`rules::key::mode::major_third_pending`): no new group has
/// begun since, the triad ending no phrase, and neither the minor third nor the minor sixth, which the subdominant
/// triad holds, has sounded since.
pub fn picardy_over(local: Key, heard: &Heard) -> Key {
    let turns = local.mode == Mode::Minor
        && heard.chord.root != local.tonic
        && major_third_pending(local.tonic, heard.slices, heard.index);
    match turns {
        true => Key::new(local.tonic, Mode::Major),
        false => local,
    }
}

/// Returns the key whose tonic triad the chord is, if it is a major or minor triad whose root and third have
/// sounded.
fn tonic_triad_key(heard: &Heard) -> Option<Key> {
    let mode = match heard.chord.quality {
        Quality::Major => Mode::Major,
        Quality::Minor => Mode::Minor,
        _ => return None,
    };
    (heard.members & 0b11 == 0b11).then_some(Key::new(heard.chord.root, mode))
}

/// Reports whether the chord is the tonic triad of `key` or of the key on the same tonic in the other mode, its
/// root and third heard.
pub fn is_local_tonic(heard: &Heard, key: Key) -> bool {
    tonic_triad_key(heard).is_some_and(|triad| triad.tonic == key.tonic)
}

/// Reports whether the chord is `key`'s tonic triad, its root and third heard.
pub fn is_tonic_triad(heard: &Heard, key: Key) -> bool {
    tonic_triad_key(heard) == Some(key)
}
