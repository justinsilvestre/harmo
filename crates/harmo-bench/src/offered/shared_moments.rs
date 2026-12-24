//! Compares what two runs offer only at the moments where both offer something (docs/measures.md, "Doubtful readings are
//! compared where both versions offer something"). A moment with no reading holds no doubtful one, so counting it would
//! reward an engine for offering nothing.

use crate::judged_offers::JudgedOffers;
use crate::layer::judged::LayerAlternatives;
use crate::offered::lists::category_of;
use crate::offered::order::{Readings, Untied, list_readings};
use crate::practical::counts::{CategoryCounts, not_acceptable};
use crate::practical::{ACCEPTABLE, Category};

/// How many of the readings, keys or chords offered are acceptable and how many are doubtful.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub acceptable: u64,
    pub doubtful: u64,
}

impl Tally {
    fn of(categories: impl Iterator<Item = Category>) -> Tally {
        let mut tally = Tally::default();
        for category in categories {
            match category.is_acceptable() {
                true => tally.acceptable += 1,
                false => tally.doubtful += 1,
            }
        }
        tally
    }

    pub fn of_counts(counts: &CategoryCounts) -> Tally {
        Tally { acceptable: counts[..ACCEPTABLE].iter().sum(), doubtful: not_acceptable(counts) }
    }

    fn add(&mut self, other: Tally, times: u64) {
        self.acceptable += times * other.acceptable;
        self.doubtful += times * other.doubtful;
    }
}

/// Consecutive labelled frames offered alike, with the tally of each layer at every one of them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stretch<const LAYERS: usize> {
    first: usize,
    end: usize,
    tallies: [Tally; LAYERS],
}

impl<const LAYERS: usize> Stretch<LAYERS> {
    fn offers_something(&self) -> bool {
        self.tallies.iter().any(|tally| *tally != Tally::default())
    }
}

/// What two runs offer over the moments of a piece where both offer something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shared<const LAYERS: usize> {
    /// The moments, counted in labelled frames.
    pub moments: u64,
    pub after: [Tally; LAYERS],
    pub before: [Tally; LAYERS],
}

/// The comparison of a piece in two runs, each part `None` where a run does not record what it needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SharedMoments {
    /// The whole readings, by their verdicts on the whole label, the key alone and the chord alone.
    pub whole: Option<Shared<3>>,
    /// The keys and the chords offered by layer.
    pub layers: Option<Shared<2>>,
}

impl SharedMoments {
    pub fn of(after: &JudgedOffers, before: &JudgedOffers) -> SharedMoments {
        SharedMoments {
            whole: whole_stretches(after).zip(whole_stretches(before)).map(|(a, b)| shared(&a, &b)),
            layers: layer_stretches(&after.layers)
                .zip(layer_stretches(&before.layers))
                .map(|(a, b)| shared(&a, &b)),
        }
    }
}

/// Reads the whole readings offered at each frame from the lists, or returns `None` where the lists do not add up to
/// the run's own counts, as those of a run that counted its readings in another way do not.
fn whole_stretches(judged: &JudgedOffers) -> Option<Vec<Stretch<3>>> {
    let stretch = |(first, length, readings): (usize, usize, Readings)| Stretch {
        first,
        end: first + length,
        tallies: std::array::from_fn(|layer| Tally::of(readings.iter().map(|(verdicts, _)| verdicts[layer]))),
    };
    let stretches: Vec<Stretch<3>> =
        list_readings(&judged.lists, Untied::Unordered)?.into_iter().map(stretch).collect();
    let mut listed = [Tally::default(); 3];
    for stretch in &stretches {
        let frames = (stretch.end - stretch.first) as u64;
        listed.iter_mut().zip(stretch.tallies).for_each(|(sum, tally)| sum.add(tally, frames));
    }
    let every = judged.counts.every_offered()?;
    (listed == [&every.whole, &every.key, &every.chord].map(Tally::of_counts)).then_some(stretches)
}

/// Reads the keys and chords offered by layer at each frame, or returns `None` for a run saved before they were
/// recorded.
fn layer_stretches(layers: &LayerAlternatives) -> Option<Vec<Stretch<2>>> {
    if layers.moments.is_empty() && layers.frames > 0 {
        return None;
    }
    layers.moments.iter().map(|text| parse_layer_stretch(text)).collect()
}

fn parse_layer_stretch(text: &str) -> Option<Stretch<2>> {
    let mut fields = text.split(' ');
    let (first, length) = fields.next()?.split_once('+')?;
    let first: usize = first.parse().ok()?;
    let mut tally = || -> Option<Tally> {
        let letters = fields.next()?.trim_start_matches('-');
        let categories: Option<Vec<Category>> = letters.chars().map(category_of).collect();
        Some(Tally::of(categories?.into_iter()))
    };
    Some(Stretch { first, end: first + length.parse::<usize>().ok()?, tallies: [tally()?, tally()?] })
}

/// Sums what each run offers over the frames where both offer something. Both lists are in order of frame.
fn shared<const LAYERS: usize>(after: &[Stretch<LAYERS>], before: &[Stretch<LAYERS>]) -> Shared<LAYERS> {
    let none = [Tally::default(); LAYERS];
    let mut sums = Shared { moments: 0, after: none, before: none };
    let (mut a, mut b) = (0, 0);
    while let (Some(now), Some(then)) = (after.get(a), before.get(b)) {
        let frames = now.end.min(then.end).saturating_sub(now.first.max(then.first)) as u64;
        if now.offers_something() && then.offers_something() {
            sums.moments += frames;
            for layer in 0..LAYERS {
                sums.after[layer].add(now.tallies[layer], frames);
                sums.before[layer].add(then.tallies[layer], frames);
            }
        }
        if now.end <= then.end {
            a += 1;
        } else {
            b += 1;
        }
    }
    sums
}
