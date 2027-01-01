//! The bass of a chord, where the listener may hear it over another of its notes than the lowest one at the moment
//! (docs/design/listener-state.md, "The bass, and a pedal point"):
//!
//! - **The chord goes on while its bass moves through its notes.** "Your analysis of the 'real' bass note will depend on the context,
//!   taking into account such factors as metric placement, duration, and register" (Kostka, Payne and Almén 2023, p. 134), and the
//!   figures of the other basses may be left out (pp. 115, 134).
//! - **Another chord is heard first, and the listener may still have the chord in mind over its root.** Other chords may "embellish an
//!   underlying harmony" (Burstein and Straus 2016, p. 338).
//! - **The chord is a six-four over a pedal.** "Inversions above the pedal point are not indicated" (p. 210).

use super::look_back::Ranked;
use super::six_fours::is_cadential_on;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::stray::unresolved_notes;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::label::Label;
use std::sync::Arc;

/// The bass over which a chord may be named, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RealBass {
    pub bass: Tpc,
    /// The first and last slices of the stretch that shows it.
    pub from: usize,
    pub last: usize,
    pub shown: ShownBy,
}

/// What shows a listener which note is a chord's bass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownBy {
    /// No other note of the chord lies as low in the bass while the chord goes on.
    Register,
    /// It is the chord's root, and no other bass is struck on a stronger beat or sounds longer while the chord goes on.
    MetreAndDuration,
    /// It is the root over which the chord was heard first, on a beat no weaker than any since, and no note of the chord has lain lower in
    /// the bass since. Another reading is heard first at the moment.
    Held,
    /// The note in the bass is a pedal point, sounding on under other chords at the first and last slices.
    Pedal,
}

/// The names of the chords heard first at the slice `now` over their real bass, each with the reading it renames; `rank` ranks the
/// readings at a slice, if any are offered there.
pub fn names(
    slices: &[Slice],
    now: usize,
    rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
) -> Vec<(Label, Label, RealBass)> {
    let Some(ranked) = rank(now) else { return vec![] };
    let music = Music { slices, now, ranked: &ranked, rank };
    let mut found: Vec<(Label, Label, RealBass)> = Vec::new();
    for heard in ranked.first_labels() {
        for real in music.under_pedal(heard).into_iter().chain(music.throughout(heard)) {
            let name = over(heard, real.bass);
            if name != *heard && !found.iter().any(|(other, _, _)| *other == name) {
                found.push((name, *heard, real));
            }
        }
    }
    for other in ranked.labels().filter(|other| other.inversion > 0) {
        let name = over(other, other.root);
        let is_named = ranked.labels().chain(found.iter().map(|(one, _, _)| one)).any(|one| *one == name);
        if !is_named && let Some(real) = music.held(other) {
            found.push((name, *other, real));
        }
    }
    found
}

struct Music<'a, R> {
    slices: &'a [Slice],
    now: usize,
    /// The readings at `now`.
    ranked: &'a Ranked,
    rank: &'a R,
}

impl<R: Fn(usize) -> Option<Arc<Ranked>>> Music<'_, R> {
    /// The slices after the moment in its phrase, and those before it from the last to the first.
    fn around(&self) -> (impl Iterator<Item = usize>, impl Iterator<Item = usize>) {
        let is_phrase = |at: &usize| self.slices[*at].phrase == self.slices[self.now].phrase;
        let after = (self.now + 1..self.slices.len()).take_while(is_phrase);
        (after, (0..self.now).rev().take_while(is_phrase))
    }

    fn is_first(&self, at: usize, is_it: impl Fn(&Label) -> bool) -> bool {
        (self.rank)(at).is_some_and(|ranked| ranked.first_labels().any(is_it))
    }

    /// The root of a triad over its fifth, where other chords sound over that bass before the moment and after it.
    fn under_pedal(&self, heard: &Label) -> Option<RealBass> {
        let held = self.slices[self.now].bass()?.tpc;
        let is_six_four =
            !heard.quality.is_seventh() && heard.inversion == 2 && is_same_pitch(heard.bass(), held);
        if !is_six_four {
            return None;
        }
        let stays = |at: &usize| self.slices[*at].bass().is_none_or(|bass| is_same_pitch(bass.tpc, held));
        let is_other = |at: &usize| {
            self.slices[*at].bass().is_some()
                && (self.rank)(*at)
                    .is_some_and(|ranked| ranked.first_labels().all(|other| other.root != heard.root))
        };
        let (after, before) = self.around();
        let from = before.take_while(stays).find(is_other)?;
        let last = after.take_while(stays).find(is_other)?;
        Some(RealBass { bass: heard.root, from, last, shown: ShownBy::Pedal })
    }

    /// The real basses of the chord while it goes on around the moment. A cadential six-four has none: it stands for the dominant.
    fn throughout(&self, heard: &Label) -> Vec<RealBass> {
        let Self { slices, now, .. } = *self;
        if is_cadential_on(heard.root, slices, now) || !self.may_have_another(heard) {
            return vec![];
        }
        let goes_on =
            |at: &usize| slices[*at].notes.is_empty() || self.is_first(*at, |one| is_same(one, heard));
        let (after, before) = self.around();
        let from = before.take_while(goes_on).last().unwrap_or(now);
        let last = after.take_while(goes_on).last().unwrap_or(now);
        // Over its root, the chord is heard in root position, and a later bass only gives "the bass some variety" (p. 115).
        let has_been_heard = |bass: Tpc| {
            heard.inversion > 0
                || slices[from..now]
                    .iter()
                    .any(|slice| slice.bass().is_some_and(|one| is_same_pitch(one.tpc, bass)))
        };
        shown(&slices[from..=last], heard.chord())
            .into_iter()
            .filter(|&(bass, _)| has_been_heard(bass))
            .map(|(bass, shown)| RealBass { bass, from, last, shown })
            .collect()
    }

    /// The root of a chord that the listener still has in mind under the reading heard first, in the same key: the chord was heard first
    /// over its root and has been offered ever since, and the notes of the moment belong to it or go on by step to its notes.
    fn held(&self, other: &Label) -> Option<RealBass> {
        let Self { slices, now, .. } = *self;
        let is_same_key = self.ranked.first_labels().any(|heard| heard.key == other.key);
        let is_heard_now = self.ranked.first_labels().any(|heard| is_same(heard, other));
        if !is_same_key || is_heard_now || slices[now].notes.is_empty() {
            return None;
        }
        if !unresolved_notes(slices, other.chord(), slices.len() - 1, now).is_empty() {
            return None;
        }
        let is_offered = |at: usize| {
            slices[at].notes.is_empty()
                || (self.rank)(at).is_some_and(|ranked| ranked.labels().any(|one| is_same(one, other)))
        };
        let mut since = now;
        for from in self.struck_over_root(other) {
            if !(from..since).rev().all(is_offered) {
                return None;
            }
            if self.is_first(from, |one| is_same(one, other)) {
                return Some(RealBass { bass: other.root, from, last: now, shown: ShownBy::Held });
            }
            since = from;
        }
        None
    }

    /// The slices before the moment, from the last to the first, where the chord's root is struck in the bass on a beat no weaker than any
    /// since, and no lower note of the chord has sounded in the bass since.
    fn struck_over_root(&self, other: &Label) -> impl Iterator<Item = usize> {
        let Self { slices, now, .. } = *self;
        let chord = other.chord();
        let in_bass = move |at: usize| {
            slices[at].bass().and_then(|bass| Some((member(chord, bass.tpc)?, bass.midi, bass.attacked)))
        };
        let (mut strongest, mut lowest) =
            (slices[now].metric_level, in_bass(now).map_or(i32::MAX, |(_, midi, _)| midi));
        let (_, before) = self.around();
        before.filter(move |&at| {
            strongest = strongest.max(slices[at].metric_level);
            let Some((bass, midi, is_struck)) = in_bass(at) else { return false };
            lowest = lowest.min(midi);
            let is_root = is_same_pitch(bass, chord.root) && is_struck;
            is_root && midi == lowest && slices[at].metric_level == strongest
        })
    }

    /// Whether the chord is heard first at a slice nearby where a note is struck in the bass that could be another real bass: its root,
    /// or a note lower than the moment's. This is asked first, since few readings have to be ranked for it.
    fn may_have_another(&self, heard: &Label) -> bool {
        let Self { slices, now, .. } = *self;
        let has_member = |at: &usize| {
            let notes = &slices[*at].notes;
            notes.is_empty() || notes.iter().any(|note| member(heard.chord(), note.tpc).is_some())
        };
        let lowest = slices[now].bass().map_or(i32::MAX, |bass| bass.midi);
        let is_new = |bass: Tpc| !self.ranked.labels().any(|other| *other == over(heard, bass));
        let may_be = |at: &usize| {
            let struck = slices[*at].bass().filter(|bass| bass.attacked);
            struck.and_then(|bass| Some((bass.midi, member(heard.chord(), bass.tpc)?))).is_some_and(
                |(midi, bass)| (is_same_pitch(bass, heard.root) || midi < lowest) && is_new(bass),
            )
        };
        let is_heard = |at: usize| self.is_first(at, |one| is_same(one, heard));
        let (after, before) = self.around();
        heard.inversion > 0 && after.take_while(has_member).filter(may_be).any(is_heard)
            || before.take_while(has_member).filter(may_be).any(is_heard)
    }
}

/// One of a chord's notes as its bass in a stretch: the strongest beat on which it is struck, how long it lasts, and how low it lies.
struct InBass {
    bass: Tpc,
    struck: Option<u8>,
    lasts: f64,
    lowest: i32,
}

/// The chord's notes that the stretch shows to be its real bass, where its bass moves through more than one.
fn shown(stretch: &[Slice], chord: Chord) -> Vec<(Tpc, ShownBy)> {
    let mut basses: Vec<InBass> = Vec::new();
    for slice in stretch {
        let Some(note) = slice.bass() else { continue };
        let Some(bass) = member(chord, note.tpc) else { continue };
        let at = basses.iter().position(|one| one.bass == bass).unwrap_or_else(|| {
            basses.push(InBass { bass, struck: None, lasts: 0.0, lowest: i32::MAX });
            basses.len() - 1
        });
        let one = &mut basses[at];
        one.lasts += slice.duration;
        one.lowest = one.lowest.min(note.midi);
        if note.attacked {
            one.struck = one.struck.max(Some(slice.metric_level));
        }
    }
    if basses.len() < 2 {
        return vec![];
    }
    let strongest = basses.iter().filter_map(|one| one.struck).max();
    let longest = basses.iter().map(|one| one.lasts).fold(0.0, f64::max);
    let lowest = basses.iter().map(|one| one.lowest).min();
    let shown_by = |one: &InBass| {
        let leads =
            is_same_pitch(one.bass, chord.root) && one.struck == strongest && one.lasts >= longest - 1e-6;
        let shown = match Some(one.lowest) == lowest {
            true => Some(ShownBy::Register),
            false => leads.then_some(ShownBy::MetreAndDuration),
        };
        Some((one.bass, one.struck.and(shown)?))
    };
    basses.iter().filter_map(shown_by).collect()
}

fn over(heard: &Label, bass: Tpc) -> Label {
    Label::new(heard.key, heard.tonicized, heard.chord(), bass)
}

/// Whether the two name one chord in one key, with its seventh or without.
fn is_same(one: &Label, other: &Label) -> bool {
    let triad = |label: &Label| label.quality.triad().unwrap_or(label.quality);
    (one.key, one.tonicized, one.root) == (other.key, other.tonicized, other.root)
        && triad(one) == triad(other)
}

fn is_same_pitch(one: Tpc, other: Tpc) -> bool {
    pitch_class(one) == pitch_class(other)
}

/// The chord's note of the same pitch class, if it has one.
fn member(chord: Chord, note: Tpc) -> Option<Tpc> {
    chord.members().find(|&member| is_same_pitch(member, note))
}
