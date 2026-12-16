//! The unsettled readings among those offered by the listener states (docs/design/listener-state.md, principle 2:
//! "what the notes leave undecided is one unsettled reading", which "names its options and sharpens when a note
//! tells them apart").
//!
//! The readings offered in one key are options of one unsettled reading where their holders hold, at the moment,
//! chords with the same members heard over the same bass: "a chord on D, third not yet heard" (D major or D
//! minor, ii or V/V in C); "A and C, root not yet clear" (A minor or F major); "D major, triad or seventh". So are
//! the chords a line implies where the notes state no chord, "the harmony these notes imply", which "stays
//! unsettled until a note contradicts every chord it leaves open, or a full chord sounds" (decision 13): the
//! chords that hold every note sounding. A chord that takes a note sounding as outside it is no option of that
//! reading but a reading of its own, judged alone. Once a
//! note tells the options apart, their holders hold different members, or all but one have been ruled out, and
//! the reading has sharpened.

use super::Given;
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::listener::chord_kind::{ChordKind, kind_heard};
use crate::heard::Heard;
use crate::pitch::pitch_class;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
use std::collections::HashMap;

/// What makes offered readings options of one unsettled reading: the key, and the members heard with the bass
/// named, or none where the notes state no chord. The bass named is that of the label, since which member is
/// the bass is an open question whose answers are offered as readings of their own (decision 1). So is the
/// function of one chord: the second label of a chord within an unsettled reading, such as I in F♯ minor beside
/// V/iv, answers an open question and begins a reading of its own.
type Unsettled = (Options, usize);

/// The key of a reading, with the members heard and the bass named of its chord where the notes state one.
type Options = (Key, Option<(u16, u8)>);

/// Returns, for each reading offered, the place of the unsettled reading it is an option of; a reading that is no
/// option of another has a place of its own. The members heard of a reading's chord are those heard in any history
/// it is offered from, so that which of them is listed first decides nothing (principle 5). Where one unsettled
/// reading names a chord more than once, the labels of that chord are told apart in a fixed order of labels, the
/// first of each chord sharing a place, then the second, and so on, whatever order the states are held in.
pub fn unsettled_places(heard: &Heard, offered: &[Given]) -> Vec<usize> {
    let options: Vec<Option<Options>> =
        offered.iter().map(|(givers, label, _)| options_given(heard, givers, label)).collect();
    let mut readings: Vec<Option<Unsettled>> = vec![None; offered.len()];
    let mut by_chord: HashMap<(Options, Chord), Vec<usize>> = HashMap::new();
    for (index, options) in options.iter().enumerate() {
        if let Some(options) = options {
            by_chord.entry((*options, offered[index].1.chord())).or_default().push(index);
        }
    }
    for ((options, _), mut indices) in by_chord {
        indices.sort_by_cached_key(|&index| format!("{:?}", offered[index].1));
        for (count, index) in indices.into_iter().enumerate() {
            readings[index] = Some((options, count));
        }
    }
    let mut seen: Vec<Option<Unsettled>> = Vec::new();
    let mut places = Vec::with_capacity(offered.len());
    for reading in readings {
        let known = reading.and_then(|reading| seen.iter().position(|seen| *seen == Some(reading)));
        places.push(known.unwrap_or(seen.len()));
        if known.is_none() {
            seen.push(reading);
        }
    }
    places
}

/// Returns the key of a reading offered from `givers`, with the members heard of its chord in any of their
/// histories and the bass named, or none for the members where the notes state no chord in any of them.
fn options_given(heard: &Heard, givers: &[KeyHypothesisId], label: &Label) -> Option<Options> {
    let each: Vec<Options> = givers.iter().filter_map(|&holder| options_of(heard, holder, label)).collect();
    let stated = each.iter().filter_map(|(_, members)| *members);
    let members = stated.reduce(|(a, bass), (b, _)| (a | b, bass));
    each.first().map(|&(key, _)| (key, members))
}

/// Returns the key of a reading held by `holder`, with the members heard and bass named of its chord, or none for
/// the members where the notes state no chord.
fn options_of(heard: &Heard, holder: KeyHypothesisId, label: &Label) -> Option<Options> {
    let (kind, (members, _)) = kind_heard(heard, holder)?;
    Some((label.key, (kind != ChordKind::Implied).then_some((members, pitch_class(label.bass())))))
}
