//! The unsettled readings among those offered by the search (docs/design/listener-state.md, principle 2:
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
use crate::offers::offer::pool::reasons::Offered;
use crate::offers::offered::reasons::LetIn;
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
/// option of another has a place of its own. A reading offered from several histories is an option of an unsettled
/// reading where, in any of them, the notes have not told it apart from the other options: two readings share a
/// place where some history of each holds the same members heard over the same bass, so that which history is
/// listed first decides nothing (principle 5). Where one unsettled reading names a chord more than once, the labels
/// of that chord are told apart in a fixed order of labels, the first of each chord sharing a place, then the
/// second, and so on, whatever order the states are held in.
pub fn unsettled_places(heard: &Heard, offered: &[Given]) -> Vec<usize> {
    let mut by_chord: HashMap<(Options, Chord), Vec<usize>> = HashMap::new();
    for (index, given) in offered.iter().enumerate() {
        let label = &given.label;
        let mut each: Vec<Options> =
            given.from.iter().filter_map(|&from| options_of(heard, from, label)).collect();
        each.sort_unstable();
        each.dedup();
        for options in each {
            by_chord.entry((options, label.chord())).or_default().push(index);
        }
    }
    // Readings joined by an unsettled reading they are options of, as a forest of parents.
    let mut parent: Vec<usize> = (0..offered.len()).collect();
    fn root(parent: &mut [usize], mut index: usize) -> usize {
        while parent[index] != index {
            parent[index] = parent[parent[index]];
            index = parent[index];
        }
        index
    }
    let mut first_of: HashMap<Unsettled, usize> = HashMap::new();
    for ((options, _), mut indices) in by_chord {
        indices.sort_by_cached_key(|&index| format!("{:?}", offered[index].label));
        for (count, index) in indices.into_iter().enumerate() {
            let first = *first_of.entry((options, count)).or_insert(index);
            let (a, b) = (root(&mut parent, first), root(&mut parent, index));
            parent[a.max(b)] = a.min(b);
        }
    }
    let mut seen: Vec<usize> = Vec::new();
    let mut places = Vec::with_capacity(offered.len());
    for index in 0..offered.len() {
        let group = root(&mut parent, index);
        let known = seen.iter().position(|&seen| seen == group);
        places.push(known.unwrap_or(seen.len()));
        if known.is_none() {
            seen.push(group);
        }
    }
    places
}

/// Returns the key of a reading held by `holder`, with the members heard and bass named of its chord, or none for
/// the members where the notes state no chord. A triad that the holder's seventh chord goes on as has not the member that chord
/// has let go of.
fn options_of(heard: &Heard, (holder, why): (KeyHypothesisId, LetIn), label: &Label) -> Option<Options> {
    let (kind, (mut members, _)) = kind_heard(heard, holder)?;
    if let LetIn::Held(Offered::GoesOnAs(let_go, _)) = why {
        members = let_go.steps().fold(members, |set, step| set & !(1 << pitch_class(step.from.tpc())));
    }
    Some((label.key, (kind != ChordKind::Implied).then_some((members, pitch_class(label.bass())))))
}
