//! A chord that goes on at a moment while another is heard first there, because the notes of the moment may only embellish it
//! (docs/design/listener-state.md, "Where the chord changes, and whether a short chord is a harmony"):
//!
//! - **It goes on through others:** it is heard first before the moment and after it, and the chords between come on weaker beats.
//!   Passing and neighbor chords are "created by tones that embellish an underlying harmony" (Burstein and Straus 2016, p. 338), and
//!   an analyst may label them all "or ... just the underlying harmonies" (p. 331).
//! - **It goes on from the beat:** it is heard first on the beat in which the moment lies. Chords are best heard to begin on strong
//!   beats (Temperley 2001, p. 151), so the listener may hear no change between the beats.
//!
//!   It may last over weaker beats too, up to the next downbeat, as long as the notes belong to it or go on by step to its notes.
//! - **It goes on in held notes:** its root and another of its notes are held from where it is heard first, while a line moves.
//! - **It goes on under a line alone, or in a silence:** one line states no chord in full, and the harmonies it implies are open (Kostka,
//!   Payne and Almén 2023, p. 213; Temperley 2001, p. 159). So the listener may keep the chord heard before it in mind.
//! - **It has begun before all its notes are there:** it is heard first later in the same beat, and every note of the moment belongs to
//!   it. "Some (or all) of the chord tones may appear in succession" (Burstein and Straus 2016, p. 83).
//!
//! In these, "any pitch may be treated as ornamental" that goes on by step (p. 153). `returning` asks about a chord that comes back too, to
//! weigh the chords between against it. It reads the chords alone, this the notes.

use super::look_back::Ranked;
use crate::offers::beat::{BEAT_LEVEL, unit};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::stray::every_note_resolves;
use crate::rules::key::sign::is_dominant_of;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;
use std::sync::Arc;

/// The metric level of the downbeat and of the middle of a measure, across which no chord is heard to embellish another.
const STRONG_BEAT: u8 = 3;
const DOWNBEAT: u8 = 4;

/// Where the chord is heard first that goes on at the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoesOn {
    /// At these slices before the moment and after it.
    Through { before: usize, after: usize },
    /// At this slice, the beat in which the moment lies, or a stronger beat before it in the bar.
    FromBeat(usize),
    /// At this slice, the last at which two notes or more sounded, before one line went on alone.
    UnderLine(usize),
    /// At this slice, before a line adds its seventh alone.
    WithSeventh(usize),
    /// At this slice, since which its root and another of its notes have been held while a line moves.
    InHeldNotes(usize),
    /// At this slice, later in the beat of the moment, whose notes lead into it.
    ToCome(usize),
    /// At this slice, the last before a silence in which the moment lies.
    InSilence(usize),
}

/// The chords that go on at the slice `now` while others are heard first there, each with a reading it stands beside; `rank` ranks the
/// readings at a slice, if any are offered there.
pub fn names(
    slices: &[Slice],
    now: usize,
    rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
) -> Vec<(Label, Label, GoesOn)> {
    let music = Music { slices, now, rank };
    let own = music.first(now);
    let Some(beside) = own.first() else { return vec![] };
    let mut found: Vec<(Label, GoesOn)> = Vec::new();
    if !slices[now].notes.is_empty() && slices[now].metric_level < STRONG_BEAT {
        found.extend(music.around(&own));
    }
    for (label, goes_on) in music
        .held_from_beat()
        .into_iter()
        .chain(music.in_held_notes())
        .chain(music.under_line())
        .chain(music.to_come())
    {
        let is_known = own.contains(&label) || found.iter().any(|(one, _)| *one == label);
        if !is_known {
            found.push((label, goes_on));
        }
    }
    found.into_iter().map(|(label, goes_on)| (label, *beside, goes_on)).collect()
}

/// The beats of the bar before the moment that are stronger than any since, from the last to the first, if any note sounds now.
pub fn stronger_beats(slices: &[Slice], now: usize) -> Vec<usize> {
    let level = |at: usize| slices[at].metric_level;
    let mut beats = Vec::new();
    let mut strongest = level(now);
    for beat in (0..now).rev() {
        if slices[now].notes.is_empty() || strongest >= DOWNBEAT {
            break;
        }
        if level(beat) >= BEAT_LEVEL && level(beat) > strongest {
            beats.push(beat);
        }
        strongest = strongest.max(level(beat));
    }
    beats
}

/// Whether every note from a beat to the moment belongs to the chord or goes on by step to one of its notes.
pub fn may_be_held(slices: &[Slice], chord: Chord, (beat, now): (usize, usize)) -> bool {
    (beat..=now).rev().all(|at| every_note_resolves(slices, chord, slices.len() - 1, at))
}

struct Music<'a, R> {
    slices: &'a [Slice],
    now: usize,
    rank: &'a R,
}

impl<R: Fn(usize) -> Option<Arc<Ranked>>> Music<'_, R> {
    /// The chords heard first on the beat in which the moment lies, or both before the moment and after it.
    fn around(&self, own: &[Label]) -> Vec<(Label, GoesOn)> {
        let (slices, now) = (self.slices, self.now);
        let mut found: Vec<(Label, GoesOn)> = Vec::new();
        let beat = unit(slices, now, BEAT_LEVEL).window().0;
        for before in (0..now).rev() {
            for label in self.first(before) {
                let is_asked =
                    own.iter().chain(found.iter().map(|(one, _)| one)).any(|one| is_same(one, &label));
                if is_asked || !self.may_be_embellished(&label) {
                    continue;
                }
                let through = || self.returns(&label, before).map(|after| GoesOn::Through { before, after });
                let goes_on = (before == beat).then_some(GoesOn::FromBeat(beat)).or_else(through);
                found.extend(goes_on.map(|goes_on| (label, goes_on)));
            }
            if slices[before].metric_level >= STRONG_BEAT {
                break;
            }
        }
        found
    }

    /// The chords heard first on a beat stronger than any since, where every note from there to the moment belongs to the chord or goes
    /// on by step to one of its notes.
    fn held_from_beat(&self) -> Vec<(Label, GoesOn)> {
        let (slices, now) = (self.slices, self.now);
        let held = |beat: usize| {
            let fits = move |label: &Label| {
                self.outside(label.chord()) <= 1 && may_be_held(slices, label.chord(), (beat, now))
            };
            self.first(beat).into_iter().filter(fits).map(move |label| (label, GoesOn::FromBeat(beat)))
        };
        stronger_beats(slices, now).into_iter().flat_map(held).collect()
    }

    /// The chords heard first at a slice since which their root and another of their notes have been held, while no more than one note
    /// outside them sounds now.
    fn in_held_notes(&self) -> Vec<(Label, GoesOn)> {
        let (slices, now) = (self.slices, self.now);
        let mut held: Vec<(i32, Tpc)> = slices[now].notes.iter().map(|note| (note.midi, note.tpc)).collect();
        let mut found = Vec::new();
        for from in (0..now).rev() {
            let is_held = |&(midi, _): &(i32, Tpc)| {
                let is_struck = slices[from + 1].notes.iter().any(|note| note.midi == midi && note.attacked);
                !is_struck && slices[from].notes.iter().any(|note| note.midi == midi)
            };
            held.retain(is_held);
            if held.iter().fold(0u16, |set, &(_, note)| set | 1 << pitch_class(note)).count_ones() < 2 {
                break;
            }
            let goes_on = |label: &Label| {
                let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
                held.iter().all(|&(_, note)| members.contains(&pitch_class(note)))
                    && held.iter().any(|&(_, note)| pitch_class(note) == members[0])
                    && self.outside(label.chord()) <= 1
            };
            let first = self.first(from).into_iter().filter(goes_on);
            found.extend(first.map(|label| (label, GoesOn::InHeldNotes(from))));
        }
        found
    }

    /// The chords heard first later in the moment's beat, where the notes of the moment all belong to the chord, and those until then belong
    /// to it or go on by step to one of its notes.
    fn to_come(&self) -> Vec<(Label, GoesOn)> {
        let (slices, now) = (self.slices, self.now);
        if slices[now].notes.is_empty() {
            return vec![];
        }
        let in_beat = (now + 1..slices.len()).take_while(|&at| slices[at].metric_level < BEAT_LEVEL);
        let leads_to = |at: usize| {
            let fits = move |label: &Label| {
                self.outside(label.chord()) == 0
                    && (now..at).all(|one| every_note_resolves(slices, label.chord(), slices.len() - 1, one))
            };
            self.first(at).into_iter().filter(fits).map(move |label| (label, GoesOn::ToCome(at)))
        };
        in_beat.flat_map(leads_to).collect()
    }

    /// The chords heard first at the last slice at which two notes or more sounded, where since then one line has gone on alone, either
    /// in the same bar or mostly by step, or where nothing sounds.
    fn under_line(&self) -> Vec<(Label, GoesOn)> {
        let (slices, now) = (self.slices, self.now);
        let notes_at = |at: usize| {
            let set = slices[at].notes.iter().fold(0u16, |set, note| set | 1 << pitch_class(note.tpc));
            set.count_ones()
        };
        let goes_on = match notes_at(now) {
            0 => GoesOn::InSilence,
            1 => GoesOn::UnderLine,
            _ => return vec![],
        };
        let alone = if notes_at(now) == 0 { 0 } else { 1 };
        let Some(stated) = (0..now).rev().find(|&at| notes_at(at) > alone) else { return vec![] };
        let top =
            |at: usize| slices[at].notes.iter().filter(|note| note.attacked).map(|note| note.midi).max();
        let line: Vec<i32> = (stated + 1..=now).filter_map(top).collect();
        let steps = line.windows(2).filter(|pair| (1..=3).contains(&(pair[0] - pair[1]).abs())).count();
        let is_in_bar = || slices[stated + 1..=now].iter().all(|slice| slice.metric_level < DOWNBEAT);
        let is_by_step = || line.len() > 1 && 2 * steps > line.len() - 1;
        let goes_on_so = alone == 0 || is_in_bar() || is_by_step();
        let chords = self.first(stated).into_iter();
        let with_seventh = |label: &Label| Some((self.with_seventh(label)?, GoesOn::WithSeventh(stated)));
        let sevenths: Vec<(Label, GoesOn)> =
            chords.clone().filter_map(|label| with_seventh(&label)).collect();
        let same = chords.filter(|_| goes_on_so).map(|label| (label, goes_on(stated)));
        same.chain(sevenths).collect()
    }

    /// The dominant seventh chord of a dominant triad whose seventh alone sounds at the moment.
    fn with_seventh(&self, label: &Label) -> Option<Label> {
        let is_triad =
            label.chord().quality == Quality::Major && is_dominant_of(label.chord(), label.reference_key());
        let chord = Chord::new(label.root, Quality::DominantSeventh);
        let seventh = pitch_class(chord.members().last()?);
        let notes = &self.slices[self.now].notes;
        let is_seventh = !notes.is_empty() && notes.iter().all(|note| pitch_class(note.tpc) == seventh);
        (is_triad && is_seventh).then(|| Label::new(label.key, label.tonicized, chord, label.bass()))
    }

    /// The readings heard first at a slice in the phrase of the moment.
    fn first(&self, at: usize) -> Vec<Label> {
        let is_phrase = self.slices[at].phrase == self.slices[self.now].phrase;
        let ranked = is_phrase.then(|| (self.rank)(at)).flatten();
        ranked.iter().flat_map(|ranked| ranked.first_labels().copied()).collect()
    }

    fn has(&self, at: usize, label: &Label) -> bool {
        self.first(at).iter().any(|one| is_same(one, label))
    }

    /// Whether every note of the moment belongs to the chord or goes on by step to one of its notes.
    fn may_be_embellished(&self, label: &Label) -> bool {
        every_note_resolves(self.slices, label.chord(), self.slices.len() - 1, self.now)
    }

    /// The slice at which the chord, heard first at the slice `before`, is heard first again, if the chords between come on weaker beats.
    fn returns(&self, label: &Label, before: usize) -> Option<usize> {
        let (slices, now) = (self.slices, self.now);
        let level = |at: usize| slices[at].metric_level;
        let mut later = now + 1..slices.len();
        let after = later.find(|&at| level(at) >= STRONG_BEAT || self.has(at, label))?;
        let began = (0..=before).rev().take_while(|&at| self.has(at, label)).map(level).max();
        let is_on_weaker_beats = (before + 1..after).map(level).max() < began;
        // Over another bass, the chord may have come in anew, unless the moment states hardly another chord.
        let is_over_same_bass = || self.first(after).contains(label);
        let goes_on = is_on_weaker_beats
            && self.has(after, label)
            && (is_over_same_bass() || self.outside(label.chord()) <= 1);
        goes_on.then_some(after)
    }

    /// How many pitch classes of the moment the chord lacks.
    fn outside(&self, chord: Chord) -> u32 {
        let classes = |set: u16, note| set | 1 << pitch_class(note);
        let sounding = self.slices[self.now].notes.iter().map(|note| note.tpc).fold(0, classes);
        (sounding & !chord.members().fold(0, classes)).count_ones()
    }
}

/// Whether the two name one chord in one key, over whichever bass.
fn is_same(one: &Label, other: &Label) -> bool {
    (one.key, one.tonicized, one.chord()) == (other.key, other.tonicized, other.chord())
}
