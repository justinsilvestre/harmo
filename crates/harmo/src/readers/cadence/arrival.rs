//! Hears one arrival at a time as it stands once the music after it has been heard, for the cadences of the readings
//! offered. The chords up to the arrival are those of one history of a reading. What comes after it is read from the
//! notes, the same for every history: how a dominant goes on does not depend on what each listener calls the chords
//! after it.

use super::CadenceKind;
use super::chords::{MAJOR_THIRD, cadential_dominant_key, dominant, is_root_triad, slices_in};
use super::detector::{HEARD_AHEAD, Moment, detect};
use super::judgment::{Judgment, Role};
use super::meter::authentic_level;
use super::reader::{Arrival, NOTHING_HEARD, kept_goals};
use super::repeats::{heard_segments, replaced_by};
use super::restatement::begins_restatement;

use crate::engine::model::{Function, KeySegment};
use crate::rules::chord::sounding::state;
use crate::rules::key::group_boundary::begins_group;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};
use std::ops::Range;
use std::rc::Rc;

const ROOT: usize = 0;
const THIRD: usize = 1;
const SEVENTH: usize = 3;
const MINOR_THIRD: i32 = -3;
const BEAT: f64 = 1.0;
const EPSILON: f64 = 1e-6;

/// The cadences that a history has heard, the latest first. Histories share what they have in common.
#[derive(Clone, Default)]
pub struct CadencesHeard(Option<Rc<HeardBefore>>);

struct HeardBefore {
    slice: usize,
    /// The type as first heard, before `cadence.restated_beginning` applies.
    first: Option<CadenceKind>,
    /// The type once it applies.
    kind: Option<CadenceKind>,
    earlier: CadencesHeard,
}

impl CadencesHeard {
    fn in_order(&self) -> Vec<&HeardBefore> {
        let mut all: Vec<&HeardBefore> =
            std::iter::successors(self.0.as_deref(), |heard| heard.earlier.0.as_deref()).collect();
        all.reverse();
        all
    }

    /// The cadences heard without the last, where it is a half cadence on the dominant that ends `path`.
    fn without_half_on(&self, path: &[KeySegment]) -> CadencesHeard {
        let is_dominant =
            |chord: &&KeySegment| chord.heard.chord.root == path[path.len() - 1].heard.chord.root;
        let Some(first) = path.iter().rev().take_while(is_dominant).last() else { return self.clone() };
        match self.0.as_deref() {
            Some(last)
                if last.slice >= first.heard.start as usize && last.kind == Some(CadenceKind::Half) =>
            {
                last.earlier.clone()
            }
            _ => self.clone(),
        }
    }
}

/// The music in which an arrival is heard, up to where it is judged.
#[derive(Clone, Copy)]
pub struct Music<'a> {
    pub slices: &'a [Slice],
    pub first_endings: &'a [Range<usize>],
    /// How long after a cadence arrives the listener has heard it, in quarter notes.
    pub lag: f64,
}

/// Whether a chord may arrive at a cadence after the chord before it. `hear_arrival` hears no other. It is a triad in root
/// position that first appears there, and either a dominant or the chord after a dominant that the notes state.
pub fn may_arrive(slices: &[Slice], before: &KeySegment, arrival: &KeySegment) -> bool {
    let is_after_dominant =
        || before.function.tonicized.is_some() || cadential_dominant_key(before, slices).is_some();
    may_follow(before, arrival)
        && (is_own_dominant(arrival) || states_dominant(slices, before) && is_after_dominant())
        && appears(slices, arrival)
        && !sounded_before(slices, before, arrival)
}

/// Whether `may_arrive` may hold, by what the two chords are, whenever the chord before began.
pub fn may_follow(before: &KeySegment, arrival: &KeySegment) -> bool {
    let is_applied = before.function.tonicized.is_some();
    is_root_triad(arrival, arrival.heard.chord.root)
        && (is_own_dominant(arrival) || is_applied || is_own_dominant(before))
}

/// Whether a chord is built on the fifth degree of its key, and not heard as an applied chord.
fn is_own_dominant(chord: &KeySegment) -> bool {
    chord.function.tonicized.is_none() && chord.heard.chord.root == dominant(chord.function.key)
}

/// Whether the notes state a dominant: its root sounds, and its third or seventh, since in the dominant seventh "examples
/// with the 3rd omitted are not rare" (Kostka, Payne and Almén 2023, p. 224). They sound in more than one voice: a lone voice
/// "states no dominant harmony" (`cadence.half_arrival`), whether the dominant is the last chord or the last but one.
fn states_dominant(slices: &[Slice], chord: &KeySegment) -> bool {
    let sounding = slices_in(chord, slices);
    let sounds = |index: usize| {
        let member = chord.heard.chord.members().nth(index);
        member.is_some_and(|member| sounding.iter().flat_map(|slice| &slice.notes).any(|n| n.tpc == member))
    };
    sounding.iter().any(|slice| slice.notes.len() > 1) && sounds(ROOT) && (sounds(THIRD) || sounds(SEVENTH))
}

/// Whether the arrival's chord appears where it is said to begin: one of its notes is struck there, over its root, and it
/// is more than a passing note of a lone voice. Where a single note sounds there, another joins it within a beat, before a
/// note foreign to the chord.
fn appears(slices: &[Slice], arrival: &KeySegment) -> bool {
    let (chord, at) = (arrival.heard.chord, arrival.heard.start as usize);
    let is_struck = slices[at].notes.iter().any(|n| n.attacked && chord.member_index(n.tpc).is_some());
    let is_over_root = bass(&slices[at]) == Some(chord.root);
    let is_lone = |slice: &&Slice| slice.notes.len() <= 1 && holds(chord, &slice.notes);
    let states_chord = slices[at].notes.len() > 1
        || slices[at..]
            .iter()
            .take_while(|slice| slice.start < slices[at].start + BEAT - EPSILON)
            .find(|slice| !is_lone(slice))
            .is_some_and(|slice| holds(chord, &slice.notes));
    is_struck && is_over_root && states_chord
}

/// A cadence heard to arrive.
#[derive(Clone, Debug)]
pub struct HeardArrival {
    pub judgment: Judgment,
    /// Whether a new group, or a return of earlier music, is heard to begin after its last chord.
    pub group_begins_next: bool,
}

/// Hears whether the last chord of `path`, the chords that a history heard, arrives at a cadence, after the cadences
/// heard before it. Returns the cadence where it is the goal of a passage, and the cadences heard with it.
pub fn hear_arrival(
    music: Music,
    path: &[KeySegment],
    before: &CadencesHeard,
) -> (Option<HeardArrival>, CadencesHeard) {
    let slices = music.slices;
    let none = || (None, before.clone());
    let at = path[path.len() - 1].heard.start as usize;
    let replaced = replaced_by(music.first_endings, at);
    let heard;
    let path = if replaced.is_empty() {
        path
    } else {
        heard = heard_segments(path, slices, replaced);
        &heard
    };
    let Some(index) = path.iter().position(|s| s.heard.start as usize == at).filter(|&index| index > 0)
    else {
        return none();
    };
    if !may_arrive(slices, &path[index - 1], &path[index]) {
        return none();
    }
    let moment =
        |heard_until, endings| Moment { segments: &path[..=index], index, slices, heard_until, endings };
    let judge = |moment: Moment| detect(&moment).filter(|judgment| !goes_on(&moment, judgment));
    let first = judge(moment(NOTHING_HEARD, &[]));
    let earlier = before.in_order();
    let arrivals: Vec<Arrival> = earlier
        .iter()
        .filter_map(|h| {
            Some(Arrival { slice: h.slice, kind: h.first?, heard_at: slices[h.slice].start + music.lag })
        })
        .collect();
    let judgment = judge(moment(f64::INFINITY, &arrivals));
    let (first, kind) = (first.map(|j| j.kind), judgment.as_ref().map(|j| j.kind));
    if first.is_none() && kind.is_none() {
        return none();
    }
    // A dominant that ends a group and one that goes on to its tonic are two hearings of the same progression, so a history
    // that hears the authentic cadence has not heard the half cadence on its dominant.
    let is_after_dominant = kind.is_some_and(|kind| kind != CadenceKind::Half);
    let before = if is_after_dominant { before.without_half_on(&path[..index]) } else { before.clone() };
    let earlier = before.in_order();
    let goals = earlier.iter().filter_map(|h| Some((h.slice, h.kind?))).chain(kind.map(|kind| (at, kind)));
    let is_goal = kept_goals(goals, |&goal| goal, slices).last().is_some_and(|&(slice, _)| slice == at);
    let heard = HeardBefore { slice: at, first, kind, earlier: before.clone() };
    let hear = |judgment| {
        let group_begins_next = group_begins_next(&moment(f64::INFINITY, &arrivals));
        HeardArrival { judgment, group_begins_next }
    };
    (judgment.filter(|_| is_goal).map(hear), CadencesHeard(Some(Rc::new(heard))))
}

/// Whether a new group, or a return of earlier music, begins while the arrival's chord lasts or with the next chord, the
/// first notes foreign to it that are struck over another bass.
fn group_begins_next(moment: &Moment) -> bool {
    let (slices, arrival) = (moment.slices, &moment.segments[moment.index].heard);
    let (at, chord) = (arrival.start as usize, arrival.chord);
    let is_struck = |slice: &Slice| slice.notes.iter().any(|note| note.attacked);
    let goes_beyond = |slice: &Slice| {
        is_struck(slice) && !holds(chord, &slice.notes) && bass(slice).is_some_and(|bass| bass != chord.root)
    };
    let next = (at + 1..slices.len()).find(|&next| goes_beyond(&slices[next]));
    (at + 1..=next.unwrap_or(slices.len() - 1))
        .any(|next| begins_group(slices, next) || begins_restatement(moment, next))
}

/// Whether the arrival's chord already sounded while the history held the chord before it: a cadence arrives "where the
/// final harmony of the cadential progression first appears" (Caplin 2024, p. 31), not at a later note of it (p. 47). It
/// sounded at an onset at which two or more of its members sound and nothing else, just before the arrival or among the last
/// onsets that the chord before does not account for. It also sounded where the arrival brings no member of it that did not
/// sound just before, or follows a single member alone, unless the arrival falls on a stronger beat, to which those notes
/// lead. The bass of a cadential six-four is the dominant's, and so is a note that the tonic shares with its dominant.
fn sounded_before(slices: &[Slice], before: &KeySegment, arrival: &KeySegment) -> bool {
    let (from, to) = (before.heard.start as usize, arrival.heard.start as usize);
    let (chord, earlier) = (arrival.heard.chord, before.heard.chord);
    let sounds = |slice: &Slice, member: i32| slice.notes.iter().any(|note| note.tpc == member);
    let members = |slice: &Slice| chord.members().filter(|&member| sounds(slice, member)).count();
    let over_dominant =
        |slice: &Slice| earlier.root == chord.root + 1 && bass(slice).is_some_and(|tpc| tpc == earlier.root);
    let brings_nothing_after =
        |slice: &Slice| chord.members().all(|member| sounds(slice, member) || !sounds(&slices[to], member));
    let sounding = || slices[from..to].iter().filter(|slice| !slice.notes.is_empty()).rev();
    let sounded_last = sounding().next().is_some_and(|last| {
        let is_alone = holds(chord, &last.notes) && !over_dominant(last);
        let leads_on = last.metric_level < slices[to].metric_level;
        is_alone && members(last) >= 2 || !leads_on && (is_alone || brings_nothing_after(last))
    });
    sounded_last
        || sounding()
            .take_while(|slice| !holds(earlier, &slice.notes) || holds(chord, &slice.notes))
            .filter(|slice| holds(chord, &slice.notes) && !holds(earlier, &slice.notes))
            .any(|slice| members(slice) >= 2 && !over_dominant(slice))
}

fn holds(chord: Chord, notes: &[SliceNote]) -> bool {
    notes.iter().all(|note| chord.member_index(note.tpc).is_some())
}

fn bass(slice: &Slice) -> Option<i32> {
    Slice::bass(slice).map(|note| note.tpc)
}

/// Whether the judgment hears a goal in a dominant triad that the notes after it carry on: a half cadence, or an
/// authentic cadence in the key of the dominant, where the dominant is the last chord but one of the old key.
fn goes_on(moment: &Moment, judgment: &Judgment) -> bool {
    let arrival = judgment.arrival();
    let old = judgment.chord(Role::Dominant).filter(|dominant| dominant.function.tonicized.is_some());
    match (judgment.kind, old) {
        (CadenceKind::Half, _) => is_penultimate(moment, arrival, judgment.key),
        (_, Some(dominant)) => {
            let key = dominant.function.key;
            is_penultimate(moment, &KeySegment { function: Function::diatonic(key), ..*arrival }, key)
        }
        _ => false,
    }
}

/// Whether the notes after a dominant triad show it to be the last chord but one of its group rather than its last
/// (`cadence.half_arrival`). It gains a seventh over its root within what the listener hears ahead; or, with nothing but
/// its own notes and its seventh between, or other notes over its root, its tonic is struck in the bass with its third
/// within a beat, where a cadence can arrive, and no group and no return of earlier music begins there.
fn is_penultimate(moment: &Moment, dominant: &KeySegment, key: Key) -> bool {
    let (slices, start, root) = (moment.slices, dominant.heard.start as usize, dominant.heard.chord.root);
    let with_seventh = Chord::new(root, Quality::DominantSeventh);
    let gains_seventh = slices[start..]
        .iter()
        .take_while(|slice| {
            slice.start <= slices[start].start + HEARD_AHEAD && holds(with_seventh, &slice.notes)
        })
        .any(|slice| state(&slice.notes, with_seventh) && bass(slice) == Some(root));
    if gains_seventh {
        return true;
    }
    let (quality, third) =
        if key.mode == Mode::Minor { (Quality::Minor, MINOR_THIRD) } else { (Quality::Major, MAJOR_THIRD) };
    let tonic = Chord::new(key.tonic, quality);
    let is_struck = |slice: &Slice| slice.notes.iter().any(|note| note.attacked);
    let goes_beyond = |&at: &usize| {
        let slice = &slices[at];
        is_struck(slice) && !holds(with_seventh, &slice.notes) && bass(slice).is_some_and(|bass| bass != root)
    };
    let sounds_third = |at: usize| {
        let beat = slices[at..].iter().take_while(|slice| slice.start < slices[at].start + BEAT - EPSILON);
        beat.flat_map(|slice| &slice.notes).any(|note| note.tpc == key.tonic + third)
    };
    let next = (start + 1..slices.len())
        .filter(goes_beyond)
        .find(|&at| {
            !holds(tonic, &slices[at].notes) || bass(&slices[at]) == Some(key.tonic) && sounds_third(at)
        })
        .filter(|&at| holds(tonic, &slices[at].notes));
    next.is_some_and(|at| {
        authentic_level(slices, start, at) && !begins_group(slices, at) && !begins_restatement(moment, at)
    })
}
