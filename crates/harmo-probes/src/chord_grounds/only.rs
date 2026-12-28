//! A score in which only the notes that a rule reported sound.

use harmo::pitch::{Tpc, pitch_class};
use harmo::rules::grounds::HeardNote;
use harmo::score::lines::is_same_line;
use harmo::score::slicing::{Slice, SliceNote};

/// The slices of a score, with the few notes that are heard in them.
pub struct Only<'a> {
    /// The slices with all their notes.
    pub all: &'a [Slice],
    heard: Vec<Slice>,
    /// The notes heard, by slice and place in `all`, in order.
    places: Vec<(usize, usize)>,
}

impl<'a> Only<'a> {
    pub fn of(all: &'a [Slice]) -> Only<'a> {
        let silent = |slice: &Slice| Slice { notes: Vec::new(), ..slice.clone() };
        Only { all, heard: all.iter().map(silent).collect(), places: Vec::new() }
    }

    /// Lets only the notes given be heard, each from where it is struck to where it stops.
    pub fn hears(&mut self, notes: impl IntoIterator<Item = HeardNote>) -> &mut Self {
        for &(slice, _) in &self.places {
            self.heard[slice].notes.clear();
        }
        self.places = notes.into_iter().flat_map(|note| sounding_on(self.all, note)).collect();
        self.places.sort_unstable();
        self.places.dedup();
        for &(slice, place) in &self.places {
            self.heard[slice].notes.push(self.all[slice].notes[place]);
        }
        self
    }

    pub fn slices(&self) -> &[Slice] {
        &self.heard
    }

    /// Returns the place that a note heard has now among the notes of its slice.
    pub fn place(&self, slice: usize, place: usize) -> usize {
        self.places.iter().filter(|other| other.0 == slice && other.1 < place).count()
    }

    /// Returns all the slices of the score, with a note struck besides at one of them, above or below its other notes.
    pub fn with(&self, at: usize, (tpc, is_lowest): (Tpc, bool)) -> Vec<Slice> {
        let mut slices = self.all.to_vec();
        add(&mut slices[at], tpc, is_lowest);
        slices
    }
}

/// Adds a note of the spelling to a slice, in a line of its own, above or below its other notes.
pub fn add(slice: &mut Slice, tpc: Tpc, is_lowest: bool) {
    let midi = i32::from(pitch_class(tpc)) + if is_lowest { 0 } else { 120 };
    let (attacked, melody, onset_level) = (true, false, slice.metric_level);
    let note = SliceNote { tpc, midi, attacked, part: u16::MAX, voice: u16::MAX, melody, onset_level };
    slice.notes.insert(if is_lowest { 0 } else { slice.notes.len() }, note);
}

/// Returns the places of a note in every slice in which it sounds without being struck again.
fn sounding_on(slices: &[Slice], heard: HeardNote) -> Vec<(usize, usize)> {
    let note = heard.note(slices);
    let same = |at: usize, attacked: bool| {
        let is_it = |other: &SliceNote| {
            is_same_line(other, note) && other.midi == note.midi && other.attacked == attacked
        };
        slices.get(at)?.notes.iter().position(is_it).map(|place| (at, place))
    };
    let mut places = vec![(heard.slice(), heard.place())];
    let mut is_struck = note.attacked;
    for at in (0..heard.slice()).rev() {
        if is_struck {
            break;
        }
        is_struck = same(at, true).is_some();
        let Some(place) = same(at, true).or(same(at, false)) else { break };
        places.push(place);
    }
    places.extend((heard.slice() + 1..slices.len()).map_while(|at| same(at, false)));
    places
}
