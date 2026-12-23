//! The chords heard, which `KEY_FIT` weighs beside the notes. A chord speaks for a key by its pull to the tonic: whether
//! it is the tonic triad, where the pull comes to rest, whether it holds the leading tone, and whether that tone is
//! settled or unsettled in it (`Place`).

use super::{KEYS, goings_on, key_index, key_notes, sounding};
use crate::offers::added::figure::BEAT_LEVEL;
use crate::pitch::{Tpc, pitch_class, tpc_name};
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
const STEP: f64 = 3.0;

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
}

/// What a chord heard is in a reading's key, as `Place` tells.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChordInKey {
    /// Its notes, from the root.
    pub notes: Vec<String>,
    /// Its Roman numeral, in root position; none where it is foreign to the key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub figure: Option<String>,
    /// `tonic`, `pulling`, `neutral`, `settled`, `applied` or `foreign`.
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
}

/// The chords heard in the slices, in order: on each beat, the chord whose members, and no others, sound there once the
/// notes that lean on others are resolved (`resolved_chord`), also where the notes are held over the beat from before; where
/// none does, the chord broken over the beat (`broken_chord`); and where no beat of the half bar (the bar, where it has two or
/// three beats) states one, the chord broken over all of it. A chord counts where it comes in; one that goes on, or is
/// struck again, says nothing new: "the ear tends to hear the repeated chord as an extension of the preceding one" (Aldwell,
/// Schachter and Cadwallader 2019, p. 127). A triad and its seventh chords are one chord.
pub fn heard(slices: &[Slice]) -> Vec<HeardChord> {
    let mut chords: Vec<HeardChord> = Vec::new();
    let mut from = 0;
    while from < slices.len() {
        let begins = |&at: &usize| begins_segment(slices, at);
        let to = (from + 1..slices.len()).find(begins).unwrap_or(slices.len());
        let mut stated: Vec<HeardChord> = (from..to).flat_map(|at| on_beat(slices, at)).collect();
        if stated.is_empty() && slices[from].metric_level >= BEAT_LEVEL {
            stated.extend(broken_chord(&slices[from..to]).map(|chord| HeardChord { slice: from, chord }));
        }
        for heard in stated {
            if chords.last().is_none_or(|last| identity(last.chord) != identity(heard.chord)) {
                chords.push(heard);
            }
        }
        from = to;
    }
    chords
}

/// Whether a segment of the music, the metrical unit above the beat, begins at slice `at`.
pub fn begins_segment(slices: &[Slice], at: usize) -> bool {
    at == 0 || slices[at].measure != slices[at - 1].measure || slices[at].metric_level > BEAT_LEVEL
}

/// The chords stated on the beat that slice `at` starts or is held over, in order; none where it does neither.
fn on_beat(slices: &[Slice], at: usize) -> Vec<HeardChord> {
    let slice = &slices[at];
    let (starts_beat, is_held_over) = (slice.metric_level >= BEAT_LEVEL, slice.is_held_over(BEAT_LEVEL));
    if !starts_beat && !is_held_over {
        return Vec::new();
    }
    let struck = complete_chord(slice.notes.iter().map(|note| note.tpc));
    // Held from one beat over the next, the notes sound alone on the first and move on, if at all, within the last.
    let alone = struck.filter(|_| starts_beat && is_held_over);
    let whole = resolved_chord(slices, at, struck).or(struck);
    let broken = || if starts_beat { broken_chord(&slices[at..beat_end(slices, at)]) } else { None };
    alone.into_iter().chain(whole.or_else(broken)).map(|chord| HeardChord { slice: at, chord }).collect()
}

/// One past the last slice that starts in the beat of slice `at`; that slice may be held over the next beat.
fn beat_end(slices: &[Slice], at: usize) -> usize {
    let mut end = at + 1;
    while end < slices.len()
        && slices[end].metric_level < BEAT_LEVEL
        && (end == at + 1 || !slices[end - 1].is_held_over(BEAT_LEVEL))
    {
        end += 1;
    }
    end
}

/// The chord that the notes of the slices make in succession, as if struck together: one line strikes at least three of its
/// members, no note is foreign to it, and the note that leads it in the bass stays the lowest. "Arpeggiating above a
/// sustained bass" is "the simplest way to expand a chord" (Aldwell, Schachter and Cadwallader 2019, p. 118), and the other
/// notes of an accompaniment figure "are not part of the bass line" (Kostka, Payne and Almén 2023, p. 115). For the key it
/// is worth as much as a chord struck at once: the three realizations of a C major triad in Temperley 2007, figure 6.2
/// (p. 81), count alike, as what matters is which pitch classes are present (p. 80).
fn broken_chord(slices: &[Slice]) -> Option<Chord> {
    let lead = slices[0].bass()?.midi;
    if !slices.iter().all(|slice| slice.bass().is_some_and(|bass| bass.midi >= lead)) {
        return None;
    }
    let chord = complete_chord(slices.iter().flat_map(|slice| &slice.notes).map(|note| note.tpc))?;
    let struck = || slices.iter().flat_map(|slice| &slice.notes).filter(|note| note.attacked);
    let struck_in_line = |line: (u16, u16)| {
        let notes = struck().filter(|note| (note.part, note.voice) == line);
        notes.fold(0u16, |set, note| set | 1 << pitch_class(note.tpc)).count_ones()
    };
    struck().any(|note| struck_in_line((note.part, note.voice)) >= 3).then_some(chord)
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
    let end = beat_end(slices, at);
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
pub fn log_weight(chord: Chord, key: usize) -> f64 {
    LOG_WEIGHTS[quality_index(chord)][usize::from(pitch_class(chord.root))][key]
}

/// Whether `after` is the tonic of the key with index `key` and `before` its dominant or its leading-tone chord, so that the
/// key's dominant reaches its tonic.
pub fn resolves(before: Chord, after: Chord, key: usize) -> bool {
    let degree = |chord: Chord| own_degree(pitch_class(chord.root), chord.quality, key);
    let is_dominant = match before.quality {
        Quality::Major | Quality::DominantSeventh => degree(before) == Some(DOMINANT),
        Quality::Diminished | Quality::HalfDiminishedSeventh | Quality::DiminishedSeventh => {
            degree(before) == Some(LEADING_TONE)
        }
        _ => false,
    };
    is_dominant && place(pitch_class(after.root), after.quality, key) == Place::Tonic
}

/// What `chord` is in `key`.
pub fn in_key(chord: Chord, key: Key) -> ChordInKey {
    let root = pitch_class(chord.root);
    let place = place(root, chord.quality, key_index(pitch_class(key.tonic), key.mode));
    let is_own = !matches!(place, Place::Applied { .. } | Place::Foreign);
    let leading = (pitch_class(key.tonic) + 11) % 12;
    let member = chord.members().position(|note| pitch_class(note) == leading).filter(|_| is_own);
    ChordInKey {
        notes: chord.members().map(tpc_name).collect(),
        figure: figure(chord, key),
        place: match place {
            Place::Tonic => "tonic",
            Place::Pulling => "pulling",
            Place::Neutral => "neutral",
            Place::Settled => "settled",
            Place::Applied { .. } => "applied",
            Place::Foreign => "foreign",
        },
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
fn identity(chord: Chord) -> (u8, Quality) {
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

    fn found_in(names: &str, tonic: &str, mode: Mode) -> ChordInKey {
        in_key(spelled(names).expect("a chord"), Key::new(tpc_from_name(tonic).expect("a note name"), mode))
    }

    fn steps_in(names: &str, key: usize) -> f64 {
        -log_weight(spelled(names).expect("a chord"), key) / STEP.ln()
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
        let chord = |names| spelled(names).expect("a chord");
        assert!(resolves(chord("G B D F"), chord("C E G"), C_MAJOR));
        assert!(resolves(chord("B D F"), chord("C Eb G"), C_MINOR));
        assert!(
            !resolves(chord("G Bb D"), chord("C Eb G"), C_MINOR),
            "the minor chord on V has no leading tone"
        );
        assert!(!resolves(chord("G B D"), chord("A C E"), C_MAJOR));
    }
}
