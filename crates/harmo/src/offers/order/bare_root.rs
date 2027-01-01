//! The tonic or dominant triad where only its root sounds, or its root and its fifth (docs/design/listener-state.md, "The harmony of a
//! single line or two voices").
//!
//! Where one line sounds alone, or in octaves, harmonies are implied that "are not fully stated" (Temperley 2001, p. 159). Cadences are
//! among them: "a PAC may be formed with only a single voice being expressed; by default, that voice would need to be a bass", and a
//! half cadence may be too (Caplin 2024, pp. 114–115). So the first degree alone stands for the tonic, and the fifth for the dominant. An
//! incomplete tonic triad is also common where the other voices are there (Kostka, Payne and Almén 2023, p. 222).
//!
//! The root itself may be silent after the dominant. Where only the third and the fifth sound, over the third, "the listener recognizes the
//! sonority as representing a I6 because it follows a V chord" (p. 122).

use super::goes_on::{may_be_held, stronger_beats};
use super::look_back::Ranked;
use crate::pitch::pitch_class;
use crate::rules::key::sign::is_dominant_of;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
use std::sync::Arc;

/// How the root alone is heard to state its triad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BareRoot {
    /// It sounds at the moment, in the key of the reading ranked first.
    Sounds,
    /// It sounded so on this beat, and every note since then belongs to the triad or goes on by step to one of its notes.
    OnBeat(usize),
    /// It sounds at the moment, and is the tonic of the key whose dominant was ranked first at this slice, right before it.
    AfterDominant(usize),
    /// Its third is or was in the bass without it, and all notes since the key's dominant, ranked first at this slice, belong to the tonic
    /// triad.
    ThirdAfterDominant(usize),
}

/// The triads that their root alone states at the slice `now`, each with a reading it stands beside; `rank` ranks the readings at a
/// slice, if any are offered there.
pub fn names(
    slices: &[Slice],
    now: usize,
    rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
) -> Vec<(Label, Label, BareRoot)> {
    let first = |at: usize| -> Vec<Label> {
        let is_phrase = slices[at].phrase == slices[now].phrase;
        let ranked = is_phrase.then(|| rank(at)).flatten();
        ranked.iter().flat_map(|ranked| ranked.first_labels().copied()).collect()
    };
    let own = first(now);
    let Some(beside) = own.first() else { return vec![] };
    let beats = stronger_beats(slices, now);
    let mut found: Vec<(Label, Label, BareRoot)> = Vec::new();
    for reading in &own {
        let sounds = bare_triad(reading.key, &slices[now]).map(|name| (name, *reading, BareRoot::Sounds));
        let on_beat = beats.iter().filter_map(|&beat| {
            let name = bare_triad(reading.key, &slices[beat]).filter(|name| name.inversion == 0)?;
            may_be_held(slices, name.chord(), (beat, now)).then_some((name, *reading, BareRoot::OnBeat(beat)))
        });
        found.extend(sounds.into_iter().chain(on_beat));
    }
    let before = (0..now)
        .rev()
        .find(|&at| !slices[at].notes.is_empty() && classes(&slices[at]) != classes(&slices[now]));
    let dominants = before.into_iter().flat_map(|at| first(at).into_iter().map(move |label| (at, label)));
    for (at, dominant) in dominants {
        let key = dominant.key;
        if dominant.tonicized.is_some() || !is_dominant_of(dominant.chord(), key) {
            continue;
        }
        let tonic =
            bare_triad(key, &slices[now]).filter(|name| name.root == key.tonic && name.inversion == 0);
        found.extend(tonic.map(|name| (name, *beside, BareRoot::AfterDominant(at))));
    }
    let after = third_after_dominant(slices, now, &first);
    found.extend(after.map(|(name, at)| (name, *beside, BareRoot::ThirdAfterDominant(at))));
    found
}

/// The tonic triad over its third, where that is in the bass without the root after the dominant of its key, and the slice of that dominant.
/// It lasts while only its notes sound.
fn third_after_dominant(
    slices: &[Slice],
    now: usize,
    first: &impl Fn(usize) -> Vec<Label>,
) -> Option<(Label, usize)> {
    if slices[now].notes.is_empty() {
        return None;
    }
    let mut since = classes(&slices[now]);
    for at in (0..now).rev() {
        let is_dominant =
            |label: &Label| label.tonicized.is_none() && is_dominant_of(label.chord(), label.key);
        if let Some(dominant) = first(at).into_iter().find(is_dominant) {
            let tonic = tonic_triad(dominant.key);
            let third = tonic.members().nth(1)?;
            let has = |set: u16, note| set & 1 << pitch_class(note) != 0;
            let is_over_third = |slice: &Slice| {
                slice.bass().is_some_and(|bass| pitch_class(bass.tpc) == pitch_class(third))
                    && !has(classes(slice), tonic.root)
            };
            let members = tonic.members().fold(0, |set, note| set | 1 << pitch_class(note));
            let is_stated = since & !members == 0
                && !has(classes(&slices[now]), tonic.root)
                && slices[at + 1..=now].iter().any(is_over_third);
            return is_stated.then(|| (Label::new(dominant.key, None, tonic, third), at));
        }
        since |= classes(&slices[at]);
        if since.count_ones() > 3 {
            break;
        }
    }
    None
}

/// The pitch classes sounding at the slice, as a bit set.
fn classes(slice: &Slice) -> u16 {
    slice.notes.iter().fold(0, |set, note| set | 1 << pitch_class(note.tpc))
}

fn tonic_triad(key: Key) -> Chord {
    let quality = match key.mode {
        Mode::Major => Quality::Major,
        Mode::Minor => Quality::Minor,
    };
    Chord::new(key.tonic, quality)
}

/// The tonic or dominant triad of the key whose root, alone or with its fifth, is all that sounds.
pub fn bare_triad(key: Key, slice: &Slice) -> Option<Label> {
    let bass = slice.bass()?;
    // A fifth up is one step on the line of fifths.
    let triads = [tonic_triad(key), Chord::new(key.tonic + 1, Quality::Major)];
    let sounds = |note| slice.notes.iter().any(|one| pitch_class(one.tpc) == pitch_class(note));
    let is_bare = |chord: &Chord| {
        let fifth = chord.root + 1;
        let is_in = |note| [chord.root, fifth].map(pitch_class).contains(&pitch_class(note));
        sounds(chord.root) && slice.notes.iter().all(|one| is_in(one.tpc))
    };
    let chord = triads.into_iter().find(is_bare)?;
    let bass = chord.members().find(|&note| pitch_class(note) == pitch_class(bass.tpc))?;
    Some(Label::new(key, None, chord, bass))
}
