//! A probe of how often the experts' own keys are out of play under the events of the search
//! (`memory::key::play`): the main expert's labels are walked as a listener's hearing, one segment for each run of
//! a label, and the keys in play are followed through them as the search follows them, an open cadence settled at
//! each slice within a run. A frame counts as out of play where the expert's key is neither the key held nor the
//! local key in play beside it, by what took it out.

use harmo::engine::bass::Bass;
use harmo::engine::model::{Category, ChordSegment, Function, KeySegment};
use harmo::memory::key::play::KeyPlay;
use harmo::score::frames::frame_slices;
use harmo::score::slicing::Slice;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;
use rayon::prelude::*;
use std::collections::BTreeMap;

/// The tallies of one or more pieces.
#[derive(Default)]
pub struct Tallies {
    /// Frames the main expert labels.
    pub frames: u64,
    /// Frames where the main expert's key is out of play, by what took it out.
    pub kinds: BTreeMap<String, u64>,
    /// The first frame of each stretch out of play, with its key, the label there and the kind.
    pub places: Vec<Place>,
    /// Of the frames out of play, those where the expert's key is on the home key's tonic, the key the opening
    /// settled on, while the key the walk holds is another: a return home not heard as one, by what took it out.
    pub home: BTreeMap<String, u64>,
}

/// A stretch out of play: the piece, its first frame, the expert's key, the label there, the kind, and where a
/// chord took the key out of play, that chord's frame and label.
pub type Place = (usize, usize, Key, Label, String, Option<(usize, Label)>);

pub fn probe(pieces: &[BenchPiece]) -> Tallies {
    let parts: Vec<Tallies> = pieces.par_iter().enumerate().map(|(i, p)| piece_tallies(i, p)).collect();
    let mut sum = Tallies::default();
    for part in parts {
        sum.frames += part.frames;
        for (kind, n) in part.kinds {
            *sum.kinds.entry(kind).or_default() += n;
        }
        sum.places.extend(part.places);
        for (kind, n) in part.home {
            *sum.home.entry(kind).or_default() += n;
        }
    }
    sum
}

fn piece_tallies(piece_index: usize, piece: &BenchPiece) -> Tallies {
    let labels = &piece.analyses[0].1;
    let at = frame_slices(&piece.slices, labels.len());
    let mut tallies = Tallies::default();
    let (mut play, mut previous): (Option<KeyPlay>, Option<Label>) = (None, None);
    let mut reason = String::new();
    let mut removed_at: Option<(usize, Label)> = None;
    let mut was_out = false;
    let mut run_start = 0;
    let mut area_start: Option<(Key, usize)> = None;
    let mut home: Option<Key> = None;
    for frame in 0..labels.len() {
        let Some(label) = labels[frame] else { continue };
        tallies.frames += 1;
        if area_start.is_none_or(|(key, _)| key.tonic != label.key.tonic) {
            area_start = Some((label.key, frame));
        }
        let starts_run = previous != Some(label) || labels[frame - 1].is_none();
        let new_slice = !starts_run && at[frame] != at[frame - 1];
        if starts_run || new_slice {
            run_start = if starts_run { at[frame] } else { run_start };
            let before = play.unwrap_or_else(|| KeyPlay::opening(label.key));
            let after = if starts_run {
                before.after(&segment_of(label, run_start, &piece.slices), &piece.slices)
            } else {
                before.settle(&piece.slices, at[frame], run_start)
            };
            if before.holds(label.key) && !after.holds(label.key) {
                reason = removal(&before, &after, label.key);
                removed_at = Some((frame, label));
            } else if !after.holds(label.key) && !before.holds(label.key) && !was_out {
                reason = format!("not brought into play: {}", kind_of(&before, &label));
                removed_at = None;
            }
            play = Some(after);
            if home.is_none() && !after.opening {
                home = Some(after.established);
            }
        }
        let out = play.is_some_and(|p| !p.opening && !p.holds(label.key));
        if out {
            let since = frame - area_start.map_or(frame, |(_, start)| start);
            let when = if since < 64 { "within 8 qn of the expert's change" } else { "later in the area" };
            *tallies.kinds.entry(format!("{when}: {reason}")).or_default() += 1;
            let home_return = home.is_some_and(|home| home.tonic == label.key.tonic);
            if home_return {
                *tallies.home.entry(format!("{when}: {reason}")).or_default() += 1;
            }
            if !was_out {
                let kind = if home_return { format!("home: {reason}") } else { reason.clone() };
                tallies.places.push((piece_index, frame, label.key, label, kind, removed_at));
            }
        }
        was_out = out;
        previous = Some(label);
    }
    tallies
}

/// The segment an expert's label gives, heard on slice `start`: its chord in root position or over its bass, every
/// member heard.
fn segment_of(label: Label, start: usize, slices: &[Slice]) -> KeySegment {
    let chord = label.chord();
    let bass = Bass { note: Some((40, label.bass())), ..Bass::default() };
    let heard = ChordSegment {
        chord,
        start: start as u32,
        duration: slices[start].duration,
        members_heard: 0b1111,
        bass,
        held_bass: None,
        listening: Default::default(),
    };
    let category = if label.tonicized.is_some() { Category::Applied } else { Category::Diatonic };
    KeySegment { heard, function: Function { key: label.key, tonicized: label.tonicized, category } }
}

/// Names the event that took a key out of play between two moments.
fn removal(before: &KeyPlay, after: &KeyPlay, key: Key) -> String {
    use harmo::memory::key::play::Tonicized;
    let lapses = before.locals.each().any(|(local, stage)| {
        local.is_some_and(|local| local.tonic == key.tonic) && stage == Tonicized::AtResolution
    });
    if after.established.tonic != before.established.tonic {
        return "the key before dropped by a cadence in the local key".into();
    }
    match after.in_play() {
        Some(_) => "the local key replaced by a third key".into(),
        None if lapses && after.established == before.established => {
            "the applied chord's goal lapsed after its resolution".into()
        }
        None if before.in_play().is_some() && after.established == before.established => {
            "the local key's span ended (the music went on in the key held)".into()
        }
        None => "the local key confirmed".into(),
    }
}

/// Names how the expert's key stands to the keys in play where no sign brought it in.
fn kind_of(play: &KeyPlay, label: &Label) -> String {
    let held = play.established;
    let relation = match (signature(held) - signature(label.key)).abs() {
        _ if held.tonic == label.key.tonic => "parallel",
        0 => "relative",
        1 => "closely related",
        _ => "distant",
    };
    let local = if play.in_play().is_some() { ", another key in play" } else { "" };
    let chord = if label.tonicized.is_some() { "an applied chord" } else { "a chord of the key" };
    format!("{relation} to the key held, the expert's key entered on {chord}{local}")
}

/// The number of sharps in the key's signature, flats counted below zero.
fn signature(key: Key) -> i32 {
    use harmo::theory::key::Mode;
    match key.mode {
        Mode::Major => key.tonic,
        Mode::Minor => key.tonic - 3,
    }
}

/// Prints the tallies.
pub fn print(tallies: &Tallies) {
    let share = |n: u64| 100.0 * n as f64 / tallies.frames.max(1) as f64;
    let out: u64 = tallies.kinds.values().sum();
    println!("labelled frames: {}", tallies.frames);
    println!("main expert's key out of play: {:.2}% of frames", share(out));
    let mut kinds: Vec<_> = tallies.kinds.iter().collect();
    kinds.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    for (kind, n) in kinds {
        println!("  {kind}: {:.2}%", share(*n));
    }
    let home: u64 = tallies.home.values().sum();
    println!("of which the expert's key is the home key, another key held: {:.2}% of frames", share(home));
    let mut kinds: Vec<_> = tallies.home.iter().collect();
    kinds.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    for (kind, n) in kinds {
        println!("  {kind}: {:.2}%", share(*n));
    }
}
