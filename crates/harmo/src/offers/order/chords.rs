//! The chords heard, which `KEY_FIT` weighs beside the notes. A chord speaks for a key by its pull to the tonic: whether
//! it is the tonic triad, where the pull comes to rest, whether it holds the leading tone, and whether that tone is
//! settled or unsettled in it (`Place`).

use super::resolution::is_ornament;
use super::{KEYS, goings_on, key_index, key_notes, sounding};
use crate::offers::beat::BEAT_LEVEL;
use crate::pitch::{Tpc, pitch_class, tpc_name};
use crate::rules::key::group_boundary::begins_group;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
use serde::Serialize;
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

/// By how much less likely a chord is for each step it lies further from the tonic. The dominant's root is the third
/// overtone of the tonic, and overtones are taken to weaken as 1, 1/2, 1/3 (Krumhansl 1990, p. 56). That each further step
/// weighs as much as the dominant's one is our inference.
pub(super) const STEP: f64 = 3.0;

/// The step of a chord that the key does not explain: one beyond the farthest it does, the dominant of iii.
const FOREIGN: u32 = 5;

/// The indices of the dominant and of the leading-tone chord among the degrees.
const DOMINANT: usize = 4;
const LEADING_TONE: usize = 6;

/// The fifths from the root of a chord's goal up to the root of its dominant, and to that of its leading-tone chord.
const DOMINANT_FIFTHS: i32 = 1;
const LEADING_TONE_FIFTHS: i32 = 5;

/// What a chord is in a key, from the nearest to the tonic to the farthest.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    /// The tonic triad, where the pull comes to rest: no step.
    Tonic,
    /// A chord of the key in which the leading tone is unsettled, as a third, a seventh or part of a tritone, so that it
    /// pulls to the tonic: one step.
    Pulling,
    /// A chord of the key without the leading tone, which reaches the tonic through a chord that pulls to it: two steps.
    Neutral,
    /// A chord of the key in which the leading tone is settled, its fifth, so that it hardly pulls, as in iii: three steps.
    Settled,
    /// The chord on V or VII (`function`) of a major or minor triad of the key, on the degree `goal`: a step beyond it.
    Applied {
        goal: usize,
        goal_mode: Mode,
        function: usize,
        steps: u32,
    },
    Foreign,
}

impl Place {
    /// How many steps the chord lies from the tonic.
    fn steps(self) -> u32 {
        match self {
            Place::Tonic => 0,
            Place::Pulling => 1,
            Place::Neutral => 2,
            Place::Settled => 3,
            Place::Applied { steps, .. } => steps,
            Place::Foreign => FOREIGN,
        }
    }

    /// Its name in a finding (`ChordInKey::place`).
    fn name(self) -> &'static str {
        match self {
            Place::Tonic => "tonic",
            Place::Pulling => "pulling",
            Place::Neutral => "neutral",
            Place::Settled => "settled",
            Place::Applied { .. } => "applied",
            Place::Foreign => "foreign",
        }
    }
}

/// What a chord heard is in a reading's key, as `Place` tells.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChordInKey {
    /// Its notes, from the root.
    pub notes: Vec<String>,
    /// The slice at which it begins, which may come after the moment.
    pub slice: usize,
    /// Its Roman numeral, in root position; none where it is foreign to the key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub figure: Option<String>,
    /// `tonic`, `raised_tonic`, `pulling`, `neutral`, `settled`, `applied` or `foreign`.
    pub place: &'static str,
    /// The key's leading tone, where the chord is of the key and holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leading_tone: Option<String>,
    /// Which member of the chord that is: `root`, `third`, `fifth` or `seventh`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member: Option<&'static str>,
}

/// A chord heard, and the slice at which it begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeardChord {
    pub slice: usize,
    pub chord: Chord,
    /// The slice at which it stops sounding, where it is the tonic triad of the minor key on its root with the third raised
    /// (`raised_tonic`).
    pub raised_until: Option<usize>,
}

impl HeardChord {
    /// Whether it is the tonic of the key with index `key`: its tonic triad, or in minor that triad with the third raised.
    fn is_tonic_of(&self, key: usize) -> bool {
        let root = pitch_class(self.chord.root);
        place(root, self.chord.quality, key) == Place::Tonic
            || self.raised_until.is_some() && key == key_index(root, Mode::Minor)
    }

    /// Whether it sounds at slice `at` as the tonic triad of a minor key with the third raised.
    pub fn is_raised_at(&self, at: usize) -> bool {
        self.raised_until.is_some_and(|end| (self.slice..end).contains(&at))
    }
}

/// The chords heard in the slices, in order: on each beat, the chord whose members, and no others, sound there once the
/// notes that lean on others are resolved (`resolved_chord`), also where the notes are held over the beat from before. A chord counts where it comes in; one that goes on, or is
/// struck again, says nothing new: "the ear tends to hear the repeated chord as an extension of the preceding one" (Aldwell,
/// Schachter and Cadwallader 2019, p. 127). A triad and its seventh chords are one chord.
pub fn heard(slices: &[Slice]) -> Vec<HeardChord> {
    heard_as(slices, |last, chord| identity(last) == identity(chord))
}

/// The chords heard as `heard` gives them, but that a seventh added to a triad or let go makes another chord.
pub fn heard_apart(slices: &[Slice]) -> Vec<HeardChord> {
    heard_as(slices, |last, chord| last == chord)
}

fn heard_as(slices: &[Slice], goes_on: impl Fn(Chord, Chord) -> bool) -> Vec<HeardChord> {
    let mut chords: Vec<HeardChord> = Vec::new();
    let mut hear = |at: usize, chord: Chord| {
        if chords.last().is_none_or(|last| !goes_on(last.chord, chord)) {
            chords.push(HeardChord { slice: at, chord, raised_until: None });
        }
    };
    for (at, slice) in slices.iter().enumerate() {
        let is_held_over = slice.is_held_over(BEAT_LEVEL);
        if slice.metric_level < BEAT_LEVEL && !is_held_over {
            continue;
        }
        let struck = complete_chord(slice.notes.iter().map(|note| note.tpc));
        // Held from one beat over the next, the notes sound alone on the first and move on, if at all, within the last.
        if let Some(chord) = struck.filter(|_| slice.metric_level >= BEAT_LEVEL && is_held_over) {
            hear(at, chord);
        }
        if let Some(chord) = resolved_chord(slices, at, struck).or(struck) {
            hear(at, chord);
        }
    }
    let raised: Vec<Option<usize>> = (0..chords.len()).map(|at| raised_tonic(slices, &chords, at)).collect();
    for (heard, until) in chords.iter_mut().zip(raised) {
        heard.raised_until = until;
    }
    chords
}

/// The slice at which the chord heard at `at` stops sounding, where it is the tonic of a minor key with the third raised: a
/// major triad over its root, to which the dominant or leading-tone chord of the key on that root has gone, its third raised
/// from the minor third heard last. "The raised 3̂ in the tonic triad is called the Picardy third" (Kostka, Payne and Almén
/// 2023, p. 357). The third is raised "at the end of a phrase", while in the middle of one the major triad "usually forms
/// part of an applied chord to IV" (Burstein and Straus 2016, p. 399), or the major mode takes over
/// (`rules::key::in_play::picardy_over`). So the triad is the tonic until the music goes on to a chord on another root, and
/// after that only where it ended the phrase: a new phrase has begun since, or the dominant reached it as an authentic
/// cadence and the minor mode has come back since (`turns_minor`).
fn raised_tonic(slices: &[Slice], chords: &[HeardChord], at: usize) -> Option<usize> {
    let HeardChord { slice, chord, .. } = chords[at];
    if chord.quality != Quality::Major || !is_over_root(&slices[slice], chord) {
        return None;
    }
    let is_other = |heard: &&HeardChord| pitch_class(heard.chord.root) != pitch_class(chord.root);
    let key = key_index(pitch_class(chord.root), Mode::Minor);
    let before = chords[..at].iter().rev().find(is_other).filter(|before| leads_to(before.chord, key))?;
    let (major, minor) = (&[chord.root + 4], &[chord.root - 3]);
    let third_before = |at: &usize| sounds_plainly(slices, *at, major) != sounds_plainly(slices, *at, minor);
    let is_raised = (0..slice).rev().find(third_before).is_some_and(|at| sounds_plainly(slices, at, minor));
    let ends_phrase = |next: &HeardChord| {
        (slice + 1..=next.slice).any(|at| begins_phrase(slices, at))
            || is_cadence(slices, before, &chords[at]) && turns_minor(slices, (&chords[at], next), key)
    };
    if !is_raised || !chords[at + 1..].iter().find(is_other).is_none_or(ends_phrase) {
        return None;
    }
    let next = chords.get(at + 1).map_or(slices.len(), |next| next.slice);
    Some((slice + 1..next).find(|&at| is_left(&slices[at], chord)).unwrap_or(next))
}

/// Whether the minor mode is heard after the major triad `tonic`, up to the chord `next`: the minor third or sixth above its
/// root sounds before the music, once it has left the triad and its major third, comes back to that third. A seventh added to
/// the triad doesn't leave it. The seventh of a leading-tone chord applied to another triad tells nothing of the mode, though
/// it may be one of these notes: "either viiø7/ or vii°7/ may be used to tonicize a major triad" (Kostka, Payne and Almén 2023,
/// p. 359), so vii°7/V holds the minor third in either mode.
fn turns_minor(slices: &[Slice], (tonic, next): (&HeardChord, &HeardChord), key: usize) -> bool {
    let root = tonic.chord.root;
    let is_applied = next.chord.quality == Quality::DiminishedSeventh && !leads_to(next.chord, key);
    let tells = |note: &Tpc| !is_applied || next.chord.member_index(*note).is_none();
    let minor: Vec<Tpc> = [root - 3, root - 4].into_iter().filter(tells).collect();
    let is_major = |at: usize| sounds_plainly(slices, at, &[root + 4]);
    let mut since = tonic.slice + 1..=next.slice;
    let left = since.clone().find(|&at| is_left(&slices[at], tonic.chord) && !is_major(at));
    let turn = since.find(|&at| !is_major(at) && sounds_plainly(slices, at, &minor));
    turn.is_some_and(|turn| !(left.unwrap_or(turn)..turn).any(is_major))
}

/// Whether a note outside the chord sounds in the slice, on a beat.
fn is_left(slice: &Slice, chord: Chord) -> bool {
    slice.metric_level >= BEAT_LEVEL && slice.notes.iter().any(|note| chord.member_index(note.tpc).is_none())
}

/// Whether one of the notes sounds in slice `at` other than as a passing or neighbour note.
fn sounds_plainly(slices: &[Slice], at: usize, notes: &[Tpc]) -> bool {
    slices[at].notes.iter().any(|note| notes.contains(&note.tpc) && !is_ornament(slices, at, note))
}

/// Whether a new phrase is heard to begin at slice `at`: a new group, after a fermata or on a beat. One that begins within a
/// beat without a fermata is a figure's.
pub(super) fn begins_phrase(slices: &[Slice], at: usize) -> bool {
    let is_after_fermata = slices[at].phrase != slices[at - 1].phrase;
    (is_after_fermata || slices[at].metric_level >= BEAT_LEVEL) && begins_group(slices, at)
}

fn is_over_root(slice: &Slice, chord: Chord) -> bool {
    slice.bass().is_some_and(|bass| pitch_class(bass.tpc) == pitch_class(chord.root))
}

/// Whether the dominant chord reaches its tonic, heard over its root, as an authentic cadence does, "with both the V and I in
/// root position" (Kostka, Payne and Almén 2023, p. 145), the tonic arriving at the start of a unit above the beat, as in
/// `closes`.
pub(super) fn is_cadence(slices: &[Slice], dominant: &HeardChord, tonic: &HeardChord) -> bool {
    let is_dominant_over_root = |at: usize| is_over_root(&slices[at], dominant.chord);
    slices[tonic.slice].metric_level > BEAT_LEVEL
        && (is_dominant_over_root(dominant.slice) || is_dominant_over_root(tonic.slice - 1))
}

/// The chord that the notes struck or held at the beat's slice `at` make once those of them that lean on others have moved
/// on, down by step or up by a semitone, within the beat and over the same bass (Kostka, Payne and Almén 2023, pp. 186, 205;
/// Aldwell, Schachter and Cadwallader 2019, pp. 184, 376), where that is another chord than `struck`.
fn resolved_chord(slices: &[Slice], at: usize, struck: Option<Chord>) -> Option<Chord> {
    let bass = |slice: &Slice| slice.bass().map(|bass| pitch_class(bass.tpc));
    let notes = sounding(&slices[at..=at]);
    let leaning: Vec<(Tpc, usize, Tpc)> = notes
        .iter()
        .flat_map(|&note| goings_on(slices, (at, at + 1), note).into_iter().map(move |going| (note, going)))
        .filter(|(_, going)| matches!(going.by, -2 | -1 | 1))
        .map(|(note, going)| (note, going.at, going.to.tpc))
        .collect();
    let is_in_beat = |slice: &Slice| slice.metric_level < BEAT_LEVEL;
    // The last slice that starts in the beat may be held over the next.
    let mut end = at + 1;
    while end < slices.len()
        && is_in_beat(&slices[end])
        && (end == at + 1 || !slices[end - 1].is_held_over(BEAT_LEVEL))
    {
        end += 1;
    }
    let arrivals = (at + 1..end).filter(|&arrival| leaning.iter().any(|&(_, moved, _)| moved == arrival));
    for arrival in arrivals {
        if bass(&slices[arrival]) != bass(&slices[at]) {
            return None;
        }
        let moved = || leaning.iter().filter(move |(_, by, _)| *by <= arrival);
        let stays = |note: Tpc| {
            moved().all(|&(from, ..)| from != note) || slices[arrival].notes.iter().any(|n| n.tpc == note)
        };
        let resolved = notes.iter().copied().filter(|&note| stays(note)).chain(moved().map(|&(_, _, to)| to));
        let chord = complete_chord(resolved);
        if chord.is_some_and(|chord| struck.is_none_or(|before| identity(before) != identity(chord))) {
            return chord;
        }
    }
    None
}

/// The logarithm of the weight of `chord` in the key with index `key`: a third for each step from the tonic (`STEP`).
pub fn log_weight(heard: &HeardChord, key: usize) -> f64 {
    let chord = heard.chord;
    if heard.is_tonic_of(key) {
        return 0.0;
    }
    LOG_WEIGHTS[quality_index(chord)][usize::from(pitch_class(chord.root))][key]
}

/// How many steps the chord of a reading lies from the tonic of its key (`Place`): one beyond its goal for a chord heard in a
/// tonicized key, and `FOREIGN` for one with a note outside the key.
pub fn steps_of(label: &Label) -> u32 {
    let steps = |chord: Chord| {
        let (root, key) = (pitch_class(chord.root), key_index(pitch_class(label.key.tonic), label.key.mode));
        own_degree(root, chord.quality, key)
            .map_or(FOREIGN, |degree| own_place(root, chord.quality, degree, key).steps())
    };
    match label.tonicized {
        Some(goal) => {
            let triad = if goal.mode == Mode::Minor { Quality::Minor } else { Quality::Major };
            (steps(Chord::new(goal.tonic, triad)) + 1).min(FOREIGN)
        }
        None => steps(label.chord()),
    }
}

/// By what a reading's chord lies from the tonic of its key as far as `steps_of` counts, for an explanation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distance {
    /// It is the tonic triad.
    Tonic,
    /// It holds the leading tone, given, as a third, a seventh or part of a tritone.
    Pulling(Tpc),
    /// It is a chord of the key without the leading tone.
    Neutral,
    /// It holds the leading tone, given, only as its fifth.
    Settled(Tpc),
    /// It is applied to the tonic triad of this key, and lies a step beyond that triad.
    Applied(Key),
    /// It has a note outside the key.
    Foreign,
}

/// Returns by what the chord of a reading lies as far from the tonic of its key as `steps_of` says.
pub fn distance(label: &Label) -> Distance {
    if let Some(goal) = label.tonicized {
        return Distance::Applied(goal);
    }
    let (root, key) = (pitch_class(label.root), key_index(pitch_class(label.key.tonic), label.key.mode));
    let leading = label.key.tonic + 5;
    let place =
        own_degree(root, label.quality, key).map(|degree| own_place(root, label.quality, degree, key));
    match place {
        Some(Place::Tonic) => Distance::Tonic,
        Some(Place::Pulling) => Distance::Pulling(leading),
        Some(Place::Neutral) => Distance::Neutral,
        Some(Place::Settled) => Distance::Settled(leading),
        Some(Place::Applied { .. } | Place::Foreign) | None => Distance::Foreign,
    }
}

/// How many steps `chord` lies from the tonic of the key with index `key`, by whichever of its places there (`place`) is nearest.
pub fn steps_in(chord: Chord, key: usize) -> u32 {
    place(pitch_class(chord.root), chord.quality, key).steps()
}

/// What `chord` is in the key with index `key` (`ChordInKey::place`), as `steps_in` counts it.
pub fn place_name(chord: Chord, key: usize) -> &'static str {
    place(pitch_class(chord.root), chord.quality, key).name()
}

/// Whether `after` is the tonic of the key with index `key` and `before` its dominant or its leading-tone chord, so that the
/// key's dominant reaches its tonic.
pub fn resolves(before: &HeardChord, after: &HeardChord, key: usize) -> bool {
    leads_to(before.chord, key) && after.is_tonic_of(key)
}

/// Whether `chord` is the dominant or the leading-tone chord of the key with index `key`.
fn leads_to(chord: Chord, key: usize) -> bool {
    let degree = own_degree(pitch_class(chord.root), chord.quality, key);
    match chord.quality {
        Quality::Major | Quality::DominantSeventh => degree == Some(DOMINANT),
        Quality::Diminished | Quality::HalfDiminishedSeventh | Quality::DiminishedSeventh => {
            degree == Some(LEADING_TONE)
        }
        _ => false,
    }
}

/// Whether `chord` is the dominant, a triad or a seventh chord, of the key with index `key`.
pub(super) fn is_dominant(chord: Chord, key: usize) -> bool {
    matches!(chord.quality, Quality::Major | Quality::DominantSeventh) && leads_to(chord, key)
}

/// Whether `chord` is the dominant of the key with index `key`, or its tonic triad, which leads to it as a cadential six-four.
pub(super) fn is_dominant_or_six_four(chord: Chord, key: usize) -> bool {
    is_dominant(chord, key) || own_degree(pitch_class(chord.root), chord.quality, key) == Some(0)
}

/// Whether `chord` prepares the dominant of the key with index `key`: a chord on ii, IV or VI, or one applied to V.
pub(super) fn is_predominant(chord: Chord, key: usize) -> bool {
    let root = pitch_class(chord.root);
    match place(root, chord.quality, key) {
        Place::Applied { goal, .. } => goal == DOMINANT,
        Place::Foreign => false,
        _ => matches!(own_degree(root, chord.quality, key), Some(1 | 3 | 5)),
    }
}

/// Whether `chord` is the dominant or the leading-tone chord of another triad of the key with index `key`.
pub(super) fn is_applied(chord: Chord, key: usize) -> bool {
    matches!(place(pitch_class(chord.root), chord.quality, key), Place::Applied { .. })
}

/// Whether the chord heard belongs to the key with index `key` as naturally as to any other: its tonic, or a chord of its
/// scale, and in minor none on the subtonic, which sounds "like the V in the key of the relative major", nor the minor v, which
/// "does not have a dominant function" (Kostka, Payne and Almén 2023, p. 63).
pub(super) fn is_natural(heard: &HeardChord, key: usize) -> bool {
    let HeardChord { chord, .. } = heard;
    if heard.is_tonic_of(key) {
        return true;
    }
    let root = pitch_class(chord.root);
    let Some(degree) = own_degree(root, chord.quality, key) else { return false };
    if key.is_multiple_of(2) {
        return true;
    }
    let has = |step: u8| chord.members().any(|note| (pitch_class(note) + 12 - (key / 2) as u8) % 12 == step);
    match degree {
        4 => has(11),
        6 => root == ((key / 2 + 11) % 12) as u8,
        3 | 1 => has(8),
        _ => !has(9),
    }
}

/// What the chord heard is in `key`.
pub fn in_key(heard: &HeardChord, key: Key) -> ChordInKey {
    let chord = heard.chord;
    let root = pitch_class(chord.root);
    if heard.raised_until.is_some() && key.mode == Mode::Minor && root == pitch_class(key.tonic) {
        return ChordInKey {
            notes: chord.members().map(tpc_name).collect(),
            slice: heard.slice,
            figure: Some(Label::new(key, None, chord, chord.root).figure()),
            place: "raised_tonic",
            leading_tone: None,
            member: None,
        };
    }
    let place = place(root, chord.quality, key_index(pitch_class(key.tonic), key.mode));
    let is_own = !matches!(place, Place::Applied { .. } | Place::Foreign);
    let leading = (pitch_class(key.tonic) + 11) % 12;
    let member = chord.members().position(|note| pitch_class(note) == leading).filter(|_| is_own);
    ChordInKey {
        notes: chord.members().map(tpc_name).collect(),
        slice: heard.slice,
        figure: figure(chord, key),
        place: place.name(),
        leading_tone: member.and_then(|index| chord.members().nth(index)).map(tpc_name),
        member: member.map(|index| ["root", "third", "fifth", "seventh"][index]),
    }
}

/// The Roman numeral, in root position, by which `chord` counts in `key`, or `None` where it is foreign to the key.
fn figure(chord: Chord, key: Key) -> Option<String> {
    let root = pitch_class(chord.root);
    let spelled = |pc: u8| (key.tonic - 5..=key.tonic + 6).find(|&tpc| pitch_class(tpc) == pc);
    let numeral =
        |tonicized, root| Label::new(key, tonicized, Chord::new(root, chord.quality), root).figure();
    match place(root, chord.quality, key_index(pitch_class(key.tonic), key.mode)) {
        Place::Applied { goal, goal_mode, function, .. } => {
            let fifths = if function == DOMINANT { DOMINANT_FIFTHS } else { LEADING_TONE_FIFTHS };
            let goal_root = spelled(pitch_class(chord.root - fifths))?;
            let tonicized = (goal != 0).then(|| Key::new(goal_root, goal_mode));
            Some(numeral(tonicized, goal_root + fifths))
        }
        Place::Foreign => None,
        _ => Some(numeral(None, spelled(root)?)),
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
pub(super) fn identity(chord: Chord) -> (u8, Quality) {
    (pitch_class(chord.root), chord.quality.triad().unwrap_or(chord.quality))
}

fn quality_index(chord: Chord) -> usize {
    QUALITIES.iter().position(|&quality| quality == chord.quality).expect("a chord that counts")
}

/// `log_weight` by the chord's quality as `QUALITIES` numbers it, the pitch class of its root and the key.
static LOG_WEIGHTS: LazyLock<[[[f64; KEYS]; 12]; QUALITIES.len()]> = LazyLock::new(|| {
    QUALITIES.map(|quality| {
        std::array::from_fn(|root| {
            std::array::from_fn(|key| -f64::from(place(root as u8, quality, key).steps()) * STEP.ln())
        })
    })
});

fn place(root: u8, quality: Quality, key: usize) -> Place {
    if let Some(degree) = own_degree(root, quality, key) {
        return own_place(root, quality, degree, key);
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
        .find_map(|&(triad, goal_mode)| {
            let goal = own_degree(goal_root, triad, key)?;
            let steps = own_place(goal_root, triad, goal, key).steps() + 1;
            Some(Place::Applied { goal, goal_mode, function, steps })
        })
        .unwrap_or(Place::Foreign)
}

/// The place of a chord of the key, on `degree`, by its leading tone. That tone is settled where it makes a perfect fifth
/// with the root, the simplest ratio two notes of a chord can have after the octave, and unsettled as a third or a seventh
/// or where the chord holds the tritone above it.
fn own_place(root: u8, quality: Quality, degree: usize, key: usize) -> Place {
    let tonic_triad = if key % 2 == 1 { Quality::Minor } else { Quality::Major };
    if degree == 0 && quality == tonic_triad {
        return Place::Tonic;
    }
    let leading = (key as u8 / 2 + 11) % 12;
    let members: Vec<u8> =
        quality.template().iter().map(|fifths| (i32::from(root) + 7 * fifths).rem_euclid(12) as u8).collect();
    match members.iter().position(|&member| member == leading) {
        None => Place::Neutral,
        Some(1 | 3) => Place::Pulling,
        Some(_) if members.contains(&((leading + 6) % 12)) => Place::Pulling,
        Some(_) => Place::Settled,
    }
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

    fn heard_of(names: &str) -> HeardChord {
        HeardChord { slice: 0, chord: spelled(names).expect("a chord"), raised_until: None }
    }

    fn found_in(names: &str, tonic: &str, mode: Mode) -> ChordInKey {
        in_key(&heard_of(names), Key::new(tpc_from_name(tonic).expect("a note name"), mode))
    }

    fn steps_in(names: &str, key: usize) -> f64 {
        -log_weight(&heard_of(names), key) / STEP.ln()
    }

    const C_MAJOR: usize = 0;
    const C_MINOR: usize = 1;

    #[test]
    fn a_distance_is_told_by_what_makes_it_so_many_steps() {
        let (c, a_minor) = (Key::new(0, Mode::Major), Key::new(3, Mode::Minor));
        let chords = (-6..=10).flat_map(|root| QUALITIES.map(|quality| Chord::new(root, quality)));
        for (chord, key) in chords.flat_map(|chord| [(chord, c), (chord, a_minor)]) {
            let label = Label::new(key, None, chord, chord.root);
            let steps = match distance(&label) {
                Distance::Tonic => 0,
                Distance::Pulling(_) => 1,
                Distance::Neutral => 2,
                Distance::Settled(_) => 3,
                Distance::Foreign => FOREIGN,
                Distance::Applied(_) => panic!("{label:?} is applied to nothing"),
            };
            assert_eq!(steps, steps_of(&label), "{label:?}");
        }
        let applied = Label::new(c, Some(Key::new(1, Mode::Major)), Chord::new(2, Quality::Major), 2);
        assert_eq!(
            (distance(&applied), steps_of(&applied)),
            (Distance::Applied(Key::new(1, Mode::Major)), 2)
        );
    }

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

    /// In C, the tonic triad lies nearest, then the chords whose leading tone is unsettled, G–B–D, G⁷, B–D–F and C–E–G–B, then
    /// those without it, then E–G–B, where B is the fifth.
    #[test]
    fn a_chord_of_the_key_lies_as_near_the_tonic_as_its_leading_tone_pulls() {
        let steps =
            |chords: &[&str], key| chords.iter().map(|c| steps_in(c, key).round() as u32).collect::<Vec<_>>();
        assert_eq!(steps(&["C E G", "G B D", "G B D F", "B D F", "C E G B"], C_MAJOR), [0, 1, 1, 1, 1]);
        assert_eq!(steps(&["D F A", "F A C", "A C E", "E G B", "E G B D"], C_MAJOR), [2, 2, 2, 3, 3]);
        assert_eq!(steps(&["C Eb G", "G B D", "G Bb D", "Bb D F", "Eb G Bb"], C_MINOR), [0, 1, 2, 2, 2]);
    }

    #[test]
    fn the_finding_names_the_leading_tone_and_its_place_in_the_chord() {
        let five = found_in("G B D", "C", Mode::Major);
        assert_eq!((five.figure.as_deref(), five.place), (Some("V"), "pulling"));
        assert_eq!((five.leading_tone.as_deref(), five.member), (Some("B"), Some("third")));
        let three = found_in("E G B", "C", Mode::Major);
        assert_eq!((three.place, three.member), ("settled", Some("fifth")));
        assert_eq!(found_in("B D F", "C", Mode::Major).member, Some("root"));
        assert_eq!(found_in("C E G", "C", Mode::Major).place, "tonic");
        assert_eq!(found_in("F A C", "C", Mode::Major).leading_tone, None);
    }

    /// A⁷ in C is the dominant of ii, F♯, A, C and E♭ the leading-tone chord of V, and B major the dominant of iii.
    #[test]
    fn an_applied_chord_lies_a_step_beyond_its_goal() {
        assert_eq!(steps_in("F# A C Eb", C_MAJOR).round(), 2.0);
        assert_eq!(steps_in("A C# E G", C_MAJOR).round(), 3.0);
        assert_eq!(steps_in("B D# F#", C_MAJOR).round(), 4.0);
        let figure = |names| found_in(names, "C", Mode::Major).figure;
        assert_eq!(figure("A C# E G").as_deref(), Some("V7/ii"));
        assert_eq!(figure("F# A C Eb").as_deref(), Some("viio7/V"));
        assert_eq!(figure("B D F Ab").as_deref(), Some("viio7"));
    }

    /// F♯ major in C would be the dominant of B, whose triad in C is diminished.
    #[test]
    fn any_other_chord_lies_a_step_beyond_the_farthest() {
        assert_eq!(steps_in("F# A# C#", C_MAJOR).round(), 5.0);
        assert_eq!(found_in("F# A# C#", "C", Mode::Major).figure, None);
    }

    #[test]
    fn a_key_s_dominant_or_leading_tone_chord_resolves_to_its_tonic() {
        let resolves = |before, after, key| resolves(&heard_of(before), &heard_of(after), key);
        assert!(resolves("G B D F", "C E G", C_MAJOR));
        assert!(resolves("B D F", "C Eb G", C_MINOR));
        assert!(!resolves("G Bb D", "C Eb G", C_MINOR), "the minor chord on V has no leading tone");
        assert!(!resolves("G B D", "A C E", C_MAJOR));
    }
}
