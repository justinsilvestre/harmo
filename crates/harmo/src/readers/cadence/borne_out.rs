//! Whether the notes bear out an authentic cadence that a history hears. A history stays in play as long as the notes do not
//! contradict it, but a cadence claims more: that something arrives. So any history may propose one, and the notes decide,
//! above all the bass. Each condition gives what it found where it fails.

use super::CadenceKind;
use super::chords::{MAJOR_THIRD, MINOR_SEVENTH};
use super::returns::returns;
use super::rules::{BASS_FIFTH_TO_FIRST, MELODY_SETTLES, MODE_HEARD, PHRASE_BEGUN};
use crate::pitch::{Tpc, tpc_name};
use crate::readers::Finding;
use crate::rules::key::group_boundary::begins_group;
use crate::score::bass_line::{BassLine, BassNote};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::key::{Key, Mode};

/// How long after the tonic's bass its chord may appear over it, and within which the melody settles, in quarter notes.
pub const SETTLES: f64 = 2.0;
/// How far back the third of the key is looked for, in quarter notes.
const MODE_BEFORE: f64 = 8.0;
/// How long a phrase lasts before an imperfect cadence can close it, in quarter notes.
const PHRASE: f64 = 4.0;
const BEAT: f64 = 1.0;
const EPSILON: f64 = 1e-6;
/// The metric level of a beat; notes at or below it lie between beats.
const OFF_BEAT: u8 = 1;
/// The largest step or skip by which the bass passes from the root of the dominant to its seventh, in semitones.
const TO_SEVENTH: i32 = 3;
/// The smallest leap by which a note between beats belongs to a figure over the note before it, in semitones.
const LEAP: i32 = 3;

const FIFTH: Tpc = 1;
const MINOR_THIRD: Tpc = -3;

/// Returns the slice at which an authentic cadence of type `kind` in `key`, heard to arrive at slice `at`, arrives by the notes:
/// where the tonic's bass is struck, which may come before the rest of its chord. Otherwise returns what stands against it.
pub fn borne_out(slices: &[Slice], at: usize, (kind, key): (CadenceKind, Key)) -> Result<usize, Finding> {
    let line = BassLine::around(slices, at);
    let arrival = bass_arrival(slices, &line, at, key.tonic)?;
    begins_with_bass(slices, at)?;
    is_mode_heard(slices, at, key)?;
    let top = settled_melody(slices, (&line, kind), at, key.tonic);
    match kind {
        CadenceKind::Pac if top.is_none_or(|top| top == key.tonic) => Ok(arrival.unwrap_or(at)),
        CadenceKind::Iac if arrival != Some(at) => {
            Err(bass_finding("the tonic's bass is not struck with its chord".into()))
        }
        CadenceKind::Iac if top.is_some_and(|top| is_third(top, key)) => has_phrase(slices, at).map(|()| at),
        _ => Err(melody_finding(top, kind)),
    }
}

/// Whether the notes bear out an authentic cadence in `key` heard to arrive at slice `at`, perfect or imperfect.
pub fn is_authentic_by_notes(slices: &[Slice], at: usize, key: Key) -> bool {
    [CadenceKind::Pac, CadenceKind::Iac].into_iter().any(|kind| borne_out(slices, at, (kind, key)).is_ok())
}

/// Returns the note struck in the bass at slice `at`, where the bass comes to it from the note a fifth above, as to a tonic from
/// the root of its dominant.
pub fn tonic_reached(slices: &[Slice], at: usize) -> Option<Tpc> {
    let line = BassLine::around(slices, at);
    let struck = line.next().filter(|note| note.slice == at)?;
    rests_on_root(line.before(), struck.tpc + FIFTH).then_some(struck.tpc)
}

fn is_third(tpc: Tpc, key: Key) -> bool {
    [MAJOR_THIRD, MINOR_THIRD].contains(&(tpc - key.tonic))
}

/// `cadence.bass_fifth_to_first`: the slice at which the bass comes to the tonic from the root of its dominant; `None` where no
/// bass is heard before.
fn bass_arrival(slices: &[Slice], line: &BassLine, at: usize, tonic: Tpc) -> Result<Option<usize>, Finding> {
    let before = line.before();
    let Some(last) = before.last() else { return Ok(None) };
    let moves_here = line.next().is_some_and(|note| note.slice == at && note.tpc != tonic);
    let is_struck_before = last.tpc == tonic && !moves_here;
    let (dominant, arrival) = if is_struck_before {
        let first = before.iter().rposition(|note| note.tpc != tonic).map_or(0, |other| other + 1);
        (&before[..first], before[first].slice)
    } else {
        (before, at)
    };
    if slices[at].start - slices[arrival].start > SETTLES + EPSILON {
        return Err(bass_finding(format!(
            "the bass has been on {} for longer than two quarter notes",
            tpc_name(tonic)
        )));
    }
    if !rests_on_root(dominant, tonic + FIFTH) {
        return Err(bass_finding(bass_moves(dominant, tonic)));
    }
    Ok(Some(arrival))
}

/// Whether the last bass notes are those of the dominant on `root`, over its root: the root is struck, and after it come only
/// itself, its seventh next to it, or higher notes that fill in the chord.
fn rests_on_root(notes: &[BassNote], root: Tpc) -> bool {
    let Some(at) = last_bass_root(notes, root) else { return false };
    let below = &notes[at];
    let is_member = |note: &BassNote| is_dominant_member(note.tpc, root);
    let is_figure_over_root = |index: usize| {
        let note = &notes[index];
        let lower =
            |other: &BassNote| other.tpc == root && other.midi < note.midi && other.level > note.level;
        notes[index.saturating_sub(4)..index].iter().any(lower)
    };
    let may_follow = |index: usize| {
        is_member(&notes[index]) || notes[index].level < OFF_BEAT || is_figure_over_root(index)
    };
    let is_within = |note: &BassNote| {
        let is_seventh_beside =
            note.tpc == root + MINOR_SEVENTH && (note.midi - below.midi).abs() <= TO_SEVENTH;
        let fills_in = note.midi > below.midi
            && note.level <= below.level.max(OFF_BEAT)
            && (is_member(note) || note.level <= below.level);
        note.tpc == root || is_seventh_beside || fills_in
    };
    (at + 1..notes.len()).all(|index| may_follow(index) && is_within(&notes[index]))
}

/// The last root struck that is a bass note. One that a figure reaches between beats, by leaping up from another note of the
/// chord, belongs to the figure: the bass is then the lower root on which the figure began, if it began on one.
fn last_bass_root(notes: &[BassNote], root: Tpc) -> Option<usize> {
    let at = notes.iter().rposition(|note| note.tpc == root)?;
    let note = &notes[at];
    let is_bass = |before: &BassNote| {
        is_dominant_member(before.tpc, root)
            && before.tpc != root
            && note.midi - before.midi >= LEAP
            && before.level >= note.level
    };
    if note.level > OFF_BEAT || !at.checked_sub(1).is_some_and(|before| is_bass(&notes[before])) {
        return Some(at);
    }
    let begins_on = |lower: &BassNote| lower.tpc == root && lower.midi < note.midi;
    let is_over_root = notes[at.saturating_sub(4)..at].iter().any(begins_on);
    is_over_root.then(|| last_bass_root(&notes[..at], root)).flatten()
}

fn is_dominant_member(tpc: Tpc, root: Tpc) -> bool {
    [0, MAJOR_THIRD, FIFTH, MINOR_SEVENTH].contains(&(tpc - root))
}

/// `cadence.bass_fifth_to_first`: a note sounding alone at the arrival is the tonic's bass, unless a lower voice enters under it
/// within the beat.
fn begins_with_bass(slices: &[Slice], at: usize) -> Result<(), Finding> {
    let [alone] = &slices[at].notes[..] else { return Ok(()) };
    let is_below = |note: &&SliceNote| {
        note.attacked && note.midi < alone.midi && (note.part, note.voice) != (alone.part, alone.voice)
    };
    let beat = slices[at + 1..].iter().take_while(|slice| slice.start < slices[at].start + BEAT - EPSILON);
    match beat.flat_map(|slice| &slice.notes).find(is_below) {
        Some(bass) => {
            let (alone, bass) = (tpc_name(alone.tpc), tpc_name(bass.tpc));
            Err(bass_finding(format!("{alone} sounds alone, before the bass enters on {bass}")))
        }
        None => Ok(()),
    }
}

/// `cadence.mode_heard`: neither the last third of the key heard before the arrival nor the first after it is that of the other
/// mode, except that a minor piece may end on a major chord.
fn is_mode_heard(slices: &[Slice], at: usize, key: Key) -> Result<(), Finding> {
    let (minor, major) = (key.tonic + MINOR_THIRD, key.tonic + MAJOR_THIRD);
    let is_minor = key.mode == Mode::Minor;
    let (own, other) = if is_minor { (minor, major) } else { (major, minor) };
    let sounds = |slice: &Slice, third: Tpc| slice.notes.iter().any(|note| note.tpc == third);
    let is_own = |slice: &Slice| match (sounds(slice, own), sounds(slice, other)) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    };
    let start = slices[at].start;
    let before = slices[..at].iter().rev().take_while(|slice| slice.start >= start - MODE_BEFORE);
    let after = slices[at..].iter().take_while(|slice| slice.start < start + SETTLES);
    let (before, after) = (before.filter_map(is_own).next(), after.filter_map(is_own).next());
    if before == Some(false) && after != Some(true) || after == Some(false) && !is_minor {
        let found = format!("{} is heard, not {}", tpc_name(other), tpc_name(own));
        return Err(Finding::new(MODE_HEARD.id, found));
    }
    Ok(())
}

/// The first note of the tonic triad on `tonic` that the melody reaches once more than the bass sounds, if it reaches one
/// within two quarter notes. Where two voices sound, the upper one is the melody, even one that carries the bass elsewhere while
/// the lower rests. For an imperfect cadence that is not enough: two voices with the third above do not show whether the lower
/// is the bass of a tonic chord or a note of a figure over another bass.
fn settled_melody(
    slices: &[Slice],
    (line, kind): (&BassLine, CadenceKind),
    at: usize,
    tonic: Tpc,
) -> Option<Tpc> {
    let window = slices[at..].iter().take_while(|slice| slice.start < slices[at].start + SETTLES - EPSILON);
    let voice = |note: &SliceNote| (note.part, note.voice);
    let has_melody = |slice: &&Slice| {
        let notes = &slice.notes;
        notes.len() >= 3
            || notes.iter().any(|note| !line.carries(note))
            || kind == CadenceKind::Pac && notes.iter().any(|note| voice(note) != voice(&notes[0]))
    };
    let top = |slice: &Slice| {
        slice
            .notes
            .iter()
            .reduce(|top, note| if note.midi > top.midi { note } else { top })
            .map(|note| note.tpc)
    };
    let is_member = |tpc: &Tpc| [0, FIFTH, MAJOR_THIRD, MINOR_THIRD].contains(&(tpc - tonic));
    window.filter(has_melody).filter_map(top).find(is_member)
}

/// `cadence.phrase_begun`: a phrase has begun that the cadence may close, and the tonic does not begin the next one.
fn has_phrase(slices: &[Slice], at: usize) -> Result<(), Finding> {
    let begins = |found: &str| Err(Finding::new(PHRASE_BEGUN.id, found.into()));
    if follows_break(slices, at) || begins_group(slices, at) {
        return begins("the tonic begins a new group, after a gap");
    }
    let begun = (1..=at).rev().find(|&slice| follows_break(slices, slice)).unwrap_or(0);
    if slices[at].start - slices[begun].start < PHRASE {
        return begins("the phrase began less than four quarter notes before");
    }
    if returns(slices, at) {
        return begins("the music that began an earlier group returns with the tonic");
    }
    Ok(())
}

/// Whether a fermata or a silence of the whole texture ends as the slice begins.
pub fn follows_break(slices: &[Slice], at: usize) -> bool {
    at > 0 && (slices[at].phrase > slices[at - 1].phrase || slices[at - 1].notes.is_empty())
}

fn bass_finding(found: String) -> Finding {
    Finding::new(BASS_FIFTH_TO_FIRST.id, found)
}

fn melody_finding(top: Option<Tpc>, kind: CadenceKind) -> Finding {
    let top = top.map_or("no note of the tonic triad".into(), tpc_name);
    let wanted = if kind == CadenceKind::Pac { "tonic" } else { "third" };
    Finding::new(MELODY_SETTLES.id, format!("the melody settles on {top}, not on the {wanted}"))
}

/// Describes the last moves of the bass to the tonic, such as "the bass goes D–A–G".
fn bass_moves(notes: &[BassNote], tonic: Tpc) -> String {
    let last = &notes[notes.len().saturating_sub(3)..];
    let names: Vec<String> = last.iter().map(|note| note.tpc).chain([tonic]).map(tpc_name).collect();
    format!("the bass goes {}, not from the root of the dominant to the tonic", names.join("–"))
}
