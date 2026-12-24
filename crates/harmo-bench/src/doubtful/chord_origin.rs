//! Over what span the histories behind a reading hear its chord, whether the chord is acceptable elsewhere in that span, and what
//! the notes say of it.

use super::notes::{HeardIn, heard_in, level_outside, outside, sounds_together};
use crate::offered::lists::ListRun;
use harmo::heard::Heard;
use harmo::offers::offer::pool::reasons::{ChordSpan, Offered};
use harmo::offers::offered::by_states::Given;
use harmo::offers::offered::reasons::LetIn;
use harmo::rules::chord::condition::change::sounds_another_chord;
use harmo::score::frames::FRAME;
use harmo::theory::chord::Chord;
use harmo::theory::label::Label;
use serde::Serialize;
use std::collections::HashMap;

/// The stretches of frames in which each chord was offered and judged acceptable, whatever its key.
pub struct AcceptableChords(HashMap<Chord, Vec<(usize, usize)>>);

impl AcceptableChords {
    pub fn of(runs: &[ListRun]) -> AcceptableChords {
        let mut chords: HashMap<Chord, Vec<(usize, usize)>> = HashMap::new();
        for run in runs {
            let end = run.first + run.length;
            for offer in run.offers.iter().filter(|offer| offer.verdicts[2].is_acceptable()) {
                let stretches = chords.entry(offer.label.chord()).or_default();
                match stretches.last_mut() {
                    Some((_, last)) if *last >= run.first => *last = end,
                    _ => stretches.push((run.first, end)),
                }
            }
        }
        AcceptableChords(chords)
    }

    pub fn has(&self, chord: &Chord, frame: usize) -> bool {
        self.is_within(chord, frame, frame + 1)
    }

    /// Whether the chord was acceptable at some frame from `first` up to `end`.
    fn is_within(&self, chord: &Chord, first: usize, end: usize) -> bool {
        let overlaps = |&(start, stop): &(usize, usize)| start < end && first < stop;
        self.0.get(chord).is_some_and(|stretches| stretches.iter().any(overlaps))
    }
}

/// How a reading's chord came to be offered at a moment. Its span runs from the first slice at which a history it is offered from
/// began it to the last at which one ends it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChordOrigin {
    /// How many quarter notes ago its span began, and how many on it ends.
    pub since: f64,
    pub until: f64,
    /// Whether the chord is acceptable in its span before the moment, and after it.
    pub acceptable_before: bool,
    pub acceptable_after: bool,
    /// Where the notes that identify it sound.
    pub heard_in: HeardIn,
    /// Whether they all sound at once anywhere in its span.
    pub sounds_whole: bool,
    /// Whether the notes sounding state another chord in full.
    pub another_stated: bool,
    /// How many of the pitch classes sounding lie outside it, and outside the expert's chord.
    pub outside: usize,
    pub outside_experts: usize,
    /// The strongest metric level at which one of those outside it was struck.
    pub outside_level: u8,
    /// Whether another reading offered leaves fewer of them outside.
    pub another_holds_more: bool,
}

impl ChordOrigin {
    pub fn of(
        heard: &Heard,
        (frame, expert): (usize, &Label),
        given: &Given,
        acceptable: &AcceptableChords,
    ) -> ChordOrigin {
        let (slices, now) = (heard.slices(), heard.now());
        let chord = given.label().chord();
        let (start, end) = span(heard, given);
        let frame_of = |time: f64| (time / FRAME).round() as usize;
        let (began, ends) = (slices[start].start, slices[end].start + slices[end].duration);
        ChordOrigin {
            since: slices[now].start - began,
            until: ends - slices[now].start,
            acceptable_before: acceptable.is_within(&chord, frame_of(began), frame),
            acceptable_after: acceptable.is_within(&chord, frame, frame_of(ends)),
            heard_in: heard_in(slices, now, chord),
            sounds_whole: sounds_together(slices, (start, end), chord),
            another_stated: sounds_another_chord(&slices[now], chord),
            outside: outside(&slices[now], chord),
            outside_experts: outside(&slices[now], expert.chord()),
            outside_level: level_outside(&slices[now], chord),
            another_holds_more: false,
        }
    }
}

/// The first and last slice at which the histories that a reading is offered from hear its chord.
fn span(heard: &Heard, given: &Given) -> ChordSpan {
    let now = heard.now();
    let of_giver = |(giver, why): &(harmo::engine::model::KeyHypothesisId, LetIn)| {
        let (LetIn::Held(held) | LetIn::Answer { held, .. }) = why;
        match held {
            Offered::BorneOut { over, .. } => *over,
            _ => ((heard.segment(*giver).heard.start as usize).min(now), now),
        }
    };
    let wider = |a: ChordSpan, b: ChordSpan| (a.0.min(b.0), a.1.max(b.1));
    given.from().iter().map(of_giver).fold((now, now), wider)
}
