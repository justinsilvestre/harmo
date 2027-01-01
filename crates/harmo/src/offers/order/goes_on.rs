//! A chord that goes on at a moment while another is heard first there, because the notes of the moment may only embellish it
//! (docs/design/listener-state.md, "Where the chord changes, and whether a short chord is a harmony"):
//!
//! - **It goes on through others:** it is heard first before the moment and after it, and the chords between come on weaker beats.
//!   Passing and neighbor chords are "created by tones that embellish an underlying harmony" (Burstein and Straus 2016, p. 338), and
//!   an analyst may label them all "or ... just the underlying harmonies" (p. 331).
//! - **It goes on from the beat:** it is heard first on the beat in which the moment lies. Chords are best heard to begin on strong
//!   beats (Temperley 2001, p. 151), so the listener may hear no change between the beats.
//!
//! In both, "any pitch may be treated as ornamental" that goes on by step (p. 153). `returning` asks about a chord that comes back too, to
//! weigh the chords between against it. It reads the chords alone, this the notes.

use super::look_back::Ranked;
use crate::offers::beat::{BEAT_LEVEL, unit};
use crate::pitch::pitch_class;
use crate::rules::chord::condition::stray::unresolved_notes;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::label::Label;
use std::sync::Arc;

/// The metric level of the downbeat and of the middle of a measure, across which no chord is heard to embellish another.
const STRONG_BEAT: u8 = 3;

/// Where the chord is heard first that goes on at the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoesOn {
    /// At these slices before the moment and after it.
    Through { before: usize, after: usize },
    /// At this slice, the beat in which the moment lies.
    FromBeat(usize),
}

/// The chords that go on at the slice `now` while others are heard first there, each with a reading it stands beside; `rank` ranks the
/// readings at a slice, if any are offered there.
pub fn names(
    slices: &[Slice],
    now: usize,
    rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
) -> Vec<(Label, Label, GoesOn)> {
    let moment = &slices[now];
    if moment.notes.is_empty() || moment.metric_level >= STRONG_BEAT {
        return vec![];
    }
    let music = Music { slices, now, rank };
    let own = music.first(now);
    let Some(beside) = own.first() else { return vec![] };
    let mut found: Vec<(Label, GoesOn)> = Vec::new();
    let beat = unit(slices, now, BEAT_LEVEL).window().0;
    for before in (0..now).rev() {
        for label in music.first(before) {
            let is_asked = own.iter().chain(found.iter().map(|(one, _)| one)).any(|one| is_same(one, &label));
            if is_asked || !music.may_be_embellished(&label) {
                continue;
            }
            let through = || music.returns(&label, before).map(|after| GoesOn::Through { before, after });
            let goes_on = (before == beat).then_some(GoesOn::FromBeat(beat)).or_else(through);
            found.extend(goes_on.map(|goes_on| (label, goes_on)));
        }
        if slices[before].metric_level >= STRONG_BEAT {
            break;
        }
    }
    found.into_iter().map(|(label, goes_on)| (label, *beside, goes_on)).collect()
}

struct Music<'a, R> {
    slices: &'a [Slice],
    now: usize,
    rank: &'a R,
}

impl<R: Fn(usize) -> Option<Arc<Ranked>>> Music<'_, R> {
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
        unresolved_notes(self.slices, label.chord(), self.slices.len() - 1, self.now).is_empty()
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
