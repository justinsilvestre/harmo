//! The order figures (docs/measures.md, "The order of the readings offered"): how soon an acceptable reading comes
//! in the list offered at each moment, read from the lists a run saves (`offered::lists`), so that they can be
//! computed alike for this run and for any saved run, old ones included.
//!
//! Readings that the order does not tell apart (`harmo::offers::order::tied_groups`) share a rank. The main figures
//! count by rank: whether an acceptable reading is within the first k ranks, and how many readings those ranks hold.
//! Beside them, a summary at equal numbers of readings: each figure's expected value over every order of the readings
//! within each rank, all equally likely, computed exactly.
//!
//! For the chord alone, a chord named in several keys counts once (`by_layer`).

use crate::offered::lists::{ListRun, Offer, OfferedLists};
use crate::practical::Category;
use harmo::pitch::Tpc;
use harmo::theory::chord::Quality;
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;
use serde::{Deserialize, Serialize};

/// The longest beginning of the list judged: the figures are given for the first 1, 2 and 3 readings offered.
pub const FIRST_K: usize = 3;

/// How a run saved without the groups of tied readings is read: what its engine is taken to have ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Untied {
    /// An engine that ordered every reading by a score, such as the scoring engine: no two readings tie.
    Scored,
    /// An engine that put the readings in no order: the readings of each moment are one group of tied readings.
    Unordered,
}

impl Untied {
    /// Says what a run saved without the groups of tied readings is taken to be.
    pub fn text(self) -> &'static str {
        match self {
            Untied::Scored => "ordered by score, with no ties",
            Untied::Unordered => "in no order, the readings of each moment all tied",
        }
    }
}

/// The counts behind the order figures of one piece, over its labelled frames whose notes state a chord. Each count
/// that depends on the order within a rank is its expected value over those orders.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrderCounts {
    /// Labelled frames whose notes state a chord.
    pub frames: u64,
    /// For each layer (whole reading, key alone, chord alone) and each k from 1 to `FIRST_K`, the frames at which a
    /// reading within the first k ranks is acceptable.
    pub rank_first: [[u64; FIRST_K]; 3],
    /// For each k from 1 to `FIRST_K`, the readings within the first k ranks, summed over the frames.
    pub rank_readings: [u64; FIRST_K],
    /// For each layer, the readings (for the chord alone, the different chords) in the ranks before the first rank that
    /// holds an acceptable one, all doubtful, summed over the frames at which some reading offered is acceptable.
    pub rank_doubtful_before: [u64; 3],
    /// For each layer and each k from 1 to `FIRST_K`, the frames at which a reading among the first k offered is
    /// acceptable, in expectation over the orders within each rank.
    pub first: [[f64; FIRST_K]; 3],
    /// For each layer, the frames at which some reading offered is acceptable.
    pub acceptable: [u64; 3],
    /// For each layer, the doubtful readings listed before the first acceptable one, summed over the frames at which
    /// some reading offered is acceptable, in expectation over the orders within each rank.
    pub doubtful_before: [f64; 3],
    /// The frames at which the first group of tied readings holds more than one reading.
    pub tied_first: u64,
    /// For each layer, the frames at which the first group of tied readings holds both an acceptable reading and one
    /// that is not, so that chance decides whether the reading listed first is acceptable.
    pub chance_first: [u64; 3],
    /// Where the doubtful readings of the whole reading stand among the acceptable ones (`Standing`): the readings
    /// offered, summed over the frames, ranked above every acceptable reading, level with the first, below it, and at
    /// frames with no acceptable reading.
    pub standing: [u64; 4],
    /// The frames at which the first rank holds only doubtful readings: where an acceptable reading is offered
    /// further down, and where none is offered. Frames at which nothing is offered are left out.
    pub first_doubtful: [u64; 2],
    /// The doubtful readings offered, summed over the frames, that are ranked above at least one acceptable reading.
    pub above_some: u64,
    /// The acceptable readings offered, summed over the frames.
    pub acceptable_readings: u64,
    /// Of them, those ranked below at least one doubtful reading.
    pub below_some: u64,
    /// For each acceptable reading offered, the doubtful readings ranked above it, summed over the frames.
    pub doubtful_above_acceptable: u64,
    /// Where this run is shown beside another, its readings at equal numbers: at each frame, as many of its first
    /// readings as the other run's first k ranks hold there (`OrderCounts::at_equal_numbers`).
    pub equal: Option<EqualCounts>,
}

/// Where a doubtful reading, judged as a whole, stands among the readings offered at its moment, by rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Standing {
    /// In a rank above that of every acceptable reading.
    Above,
    /// In the rank of the first acceptable reading.
    Level,
    /// In a rank below that of the first acceptable reading.
    Below,
    /// At a moment at which no reading offered is acceptable.
    NoAcceptable,
}

impl Standing {
    pub const ALL: [Standing; 4] =
        [Standing::Above, Standing::Level, Standing::Below, Standing::NoAcceptable];

    /// The place of this standing among `Standing::ALL`.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// Returns the standing of each reading of a list, `None` for an acceptable one, judged as a whole.
pub fn standings(readings: &[([Category; 3], usize)]) -> Vec<Option<Standing>> {
    let first = readings.iter().find(|(r, _)| r[0].is_acceptable()).map(|(_, group)| *group);
    readings
        .iter()
        .map(|(verdicts, group)| {
            if verdicts[0].is_acceptable() {
                return None;
            }
            Some(match first {
                None => Standing::NoAcceptable,
                Some(first) if *group < first => Standing::Above,
                Some(first) if *group == first => Standing::Level,
                Some(_) => Standing::Below,
            })
        })
        .collect()
}

/// Counts, for one list, ((doubtful readings ranked above some acceptable one, doubtful readings), (acceptable
/// readings, those ranked below some doubtful one, doubtful readings above an acceptable one summed over the
/// acceptable readings)). Readings in one rank are level: neither above nor below.
fn ranked_against(readings: &[([Category; 3], usize)]) -> ((u64, u64), (u64, u64, u64)) {
    let is_acceptable = |r: &([Category; 3], usize)| r.0[0].is_acceptable();
    let last_acceptable = readings.iter().filter(|r| is_acceptable(r)).map(|r| r.1).max();
    let first_doubtful = readings.iter().filter(|r| !is_acceptable(r)).map(|r| r.1).min();
    let mut doubtful = (0, 0);
    let mut acceptable = (0, 0, 0);
    for reading in readings {
        if is_acceptable(reading) {
            acceptable.0 += 1;
            acceptable.1 += u64::from(first_doubtful.is_some_and(|g| g < reading.1));
            acceptable.2 += readings.iter().filter(|r| !is_acceptable(r) && r.1 < reading.1).count() as u64;
        } else {
            doubtful.1 += 1;
            doubtful.0 += u64::from(last_acceptable.is_some_and(|g| reading.1 < g));
        }
    }
    (doubtful, acceptable)
}

/// For a list whose first rank holds only doubtful readings, whether an acceptable reading is offered further down.
pub fn first_rank_doubtful(readings: &[([Category; 3], usize)]) -> Option<bool> {
    let group = readings.first()?.1;
    let is_acceptable = |(verdicts, _): &([Category; 3], usize)| verdicts[0].is_acceptable();
    let in_first = readings.iter().take_while(|r| r.1 == group);
    if in_first.clone().any(is_acceptable) {
        return None;
    }
    Some(readings.iter().any(is_acceptable))
}

impl OrderCounts {
    /// Adds another piece's counts to these.
    pub fn merge(&mut self, other: &OrderCounts) {
        self.frames += other.frames;
        for (mine, theirs) in self.rank_first.iter_mut().flatten().zip(other.rank_first.iter().flatten()) {
            *mine += theirs;
        }
        for (mine, theirs) in self.rank_readings.iter_mut().zip(&other.rank_readings) {
            *mine += theirs;
        }
        for layer in 0..3 {
            self.rank_doubtful_before[layer] += other.rank_doubtful_before[layer];
            self.acceptable[layer] += other.acceptable[layer];
            self.doubtful_before[layer] += other.doubtful_before[layer];
            self.chance_first[layer] += other.chance_first[layer];
            for k in 0..FIRST_K {
                self.first[layer][k] += other.first[layer][k];
            }
        }
        self.tied_first += other.tied_first;
        self.standing.iter_mut().zip(other.standing).for_each(|(mine, theirs)| *mine += theirs);
        self.first_doubtful.iter_mut().zip(other.first_doubtful).for_each(|(mine, theirs)| *mine += theirs);
        self.above_some += other.above_some;
        self.acceptable_readings += other.acceptable_readings;
        self.below_some += other.below_some;
        self.doubtful_above_acceptable += other.doubtful_above_acceptable;
    }
}

/// A run's readings counted at the numbers of readings of another run's ranks, frame by frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EqualCounts {
    /// The frames counted.
    pub frames: u64,
    /// For each layer and each k, the frames at which a reading among the first n is acceptable, n being the number
    /// of readings (for the chord alone, of different chords) within the other run's first k ranks at the frame, or the
    /// whole list where it is shorter; in
    /// expectation over the orders within each of this run's ranks.
    pub first: [[f64; FIRST_K]; 3],
    /// For each k, the readings so counted, summed over the frames.
    pub readings: [u64; FIRST_K],
}

/// The readings of one list, in order, each as its verdicts on the three layers and its group of tied readings.
pub type Readings = Vec<([Category; 3], usize)>;

/// The readings of each run of frames of a piece's lists: its first frame, its length and its readings.
pub fn list_readings(lists: &OfferedLists, untied: Untied) -> Option<Vec<(usize, usize, Readings)>> {
    let chosen = chosen_readings(lists, untied)?;
    let verdicts =
        |list: Vec<(Offer, usize)>| list.into_iter().map(|(offer, group)| (offer.verdicts, group)).collect();
    Some(chosen.into_iter().map(|(first, length, list)| (first, length, verdicts(list))).collect())
}

/// A run of frames of a piece's lists: its first frame, its length and its readings, each as the offer that stands
/// for it and its group of tied readings.
pub(super) type ChosenRun = (usize, usize, Vec<(Offer, usize)>);

/// The readings of each run of frames of a piece's lists as `list_readings` takes them, each as the offer that stands
/// for it (its best option) and its group of tied readings.
pub(super) fn chosen_readings(lists: &OfferedLists, untied: Untied) -> Option<Vec<ChosenRun>> {
    let runs = lists.decode().ok()?;
    let numbers = lists.reading_numbers().ok()?;
    let ties = lists.tie_groups().ok()?;
    let read = |(index, (run, numbers)): (usize, (&ListRun, Option<Vec<usize>>))| {
        let groups = match (&ties, untied) {
            (Some(ties), _) => ties[index].clone(),
            (None, Untied::Scored) => (0..run.offers.len()).collect(),
            (None, Untied::Unordered) => vec![0; run.offers.len()],
        };
        let chosen = chosen(&run.offers, numbers.as_deref(), &groups);
        (
            run.first,
            run.length,
            chosen.into_iter().map(|(option, group)| (run.offers[option], group)).collect(),
        )
    };
    Some(runs.iter().zip(numbers).enumerate().map(read).collect())
}

/// The readings of one list in order, each with the verdicts of its best option and its group of tied readings
/// (`chosen`).
#[cfg(test)]
fn readings(offers: &[Offer], numbers: Option<&[usize]>, groups: &[usize]) -> Vec<([Category; 3], usize)> {
    chosen(offers, numbers, groups)
        .into_iter()
        .map(|(option, group)| (offers[option].verdicts, group))
        .collect()
}

/// The doubtful readings ranked above the lower of two experts' readings, where both are offered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExpertRanks {
    /// The frames where two experts differ and a reading offered is exactly each of their labels.
    pub frames: u64,
    /// At those frames, the doubtful readings ranked above the lower of the two, summed.
    pub doubtful_above: u64,
}

impl ExpertRanks {
    pub fn merge(&mut self, other: &ExpertRanks) {
        self.frames += other.frames;
        self.doubtful_above += other.doubtful_above;
    }

    /// Counts over the frames where two experts both label, `pairs` giving each frame with their two labels, in the
    /// lists a run saved. Returns `None` where the lists are malformed.
    pub fn of_lists<'a>(
        lists: &OfferedLists,
        pairs: impl Iterator<Item = (usize, (&'a Label, &'a Label))>,
    ) -> Option<ExpertRanks> {
        let runs = chosen_readings(lists, Untied::Unordered)?;
        let at: std::collections::HashMap<usize, usize> = runs
            .iter()
            .enumerate()
            .flat_map(|(index, (first, length, _))| (*first..first + length).map(move |f| (f, index)))
            .collect();
        let mut ranks = ExpertRanks::default();
        for (frame, (first, second)) in pairs {
            let Some(&index) = at.get(&frame) else { continue };
            if is_exact_match(first, second) {
                continue;
            }
            let list = &runs[index].2;
            let place =
                |label: &Label| list.iter().find(|(o, _)| is_exact_match(&o.label, label)).map(|r| r.1);
            let (Some(a), Some(b)) = (place(first), place(second)) else { continue };
            let lower = a.max(b);
            ranks.frames += 1;
            ranks.doubtful_above +=
                list.iter().filter(|(o, group)| !o.verdicts[0].is_acceptable() && *group < lower).count()
                    as u64;
        }
        Some(ranks)
    }
}

/// The verdicts of the whole readings, the keys alone and the chords alone of one list, in order: each whether it is
/// acceptable and its group of tied readings.
///
/// The whole readings and the keys are one for each reading. A chord, with its bass, that several readings name in
/// different keys counts once, in the group of the first of them, and is acceptable where it is in any of those keys,
/// as for the chords offered by layer (`layer::judged`).
fn by_layer(readings: &[(Offer, usize)]) -> [Vec<(bool, usize)>; 3] {
    let of_each = |layer: usize| {
        readings.iter().map(|(o, group)| (o.verdicts[layer].is_acceptable(), *group)).collect()
    };
    [of_each(0), of_each(1), different_chords(readings)]
}

/// A chord with its bass: its root, quality and inversion.
type ChordOverBass = (Tpc, Quality, u8);

/// The different chords of a list, as `by_layer` counts them.
fn different_chords(readings: &[(Offer, usize)]) -> Vec<(bool, usize)> {
    let mut chords: Vec<(ChordOverBass, (bool, usize))> = vec![];
    for (offer, group) in readings {
        let name = (offer.label.root, offer.label.quality, offer.label.inversion);
        let is_acceptable = offer.verdicts[2].is_acceptable();
        match chords.iter_mut().find(|(seen, _)| *seen == name) {
            Some((_, chord)) => chord.0 |= is_acceptable,
            None => chords.push((name, (is_acceptable, *group))),
        }
    }
    chords.into_iter().map(|(_, chord)| chord).collect()
}

/// For each k from 1 to `FIRST_K`, the number of readings, or of chords, within the first k ranks.
fn in_ranks(readings: &[(bool, usize)]) -> [usize; FIRST_K] {
    let mut counts = [readings.len(); FIRST_K];
    let mut rank = 0;
    for index in 1..readings.len() {
        if readings[index].1 != readings[index - 1].1 {
            rank += 1;
            if rank > FIRST_K {
                break;
            }
            counts[rank - 1] = index;
        }
    }
    counts
}

impl OrderCounts {
    /// Counts the order figures of a piece from its saved lists. `thin` says, for each frame, whether its notes state
    /// no chord; those frames are left out, as figure 1 leaves them out. `untied` says how lists saved without the
    /// groups of tied readings are read. Returns `None` where the lists are malformed.
    pub fn of_lists(lists: &OfferedLists, thin: &[bool], untied: Untied) -> Option<OrderCounts> {
        let mut counts = OrderCounts::default();
        for (first, length, readings) in chosen_readings(lists, untied)? {
            let frames = (first..first + length).filter(|&f| !thin.get(f).copied().unwrap_or(false)).count();
            if frames > 0 {
                counts.add(&readings, frames as u64);
            }
        }
        Some(counts)
    }

    /// Counts this run's readings at the numbers of readings within the first k ranks of `other`, the run it is
    /// shown beside, frame by frame (`EqualCounts`), over the frames that `other` lists whose notes state a chord.
    /// Returns `None` where either run's lists are malformed.
    pub fn at_equal_numbers(
        (this, untied): (&OfferedLists, Untied),
        other: &OfferedLists,
        thin: &[bool],
    ) -> Option<EqualCounts> {
        let mine = chosen_readings(this, untied)?;
        let at_frame: std::collections::HashMap<usize, usize> = mine
            .iter()
            .enumerate()
            .flat_map(|(index, (first, length, _))| (*first..first + length).map(move |f| (f, index)))
            .collect();
        let mut equal = EqualCounts::default();
        for (first, length, theirs) in chosen_readings(other, Untied::Unordered)? {
            let numbers = by_layer(&theirs).map(|layer| in_ranks(&layer));
            for frame in (first..first + length).filter(|&f| !thin.get(f).copied().unwrap_or(false)) {
                let readings = at_frame.get(&frame).map_or(&[][..], |&index| mine[index].2.as_slice());
                equal.add(readings, numbers);
            }
        }
        Some(equal)
    }

    /// Adds `frames` frames offered the readings given, in order, each as the offer that stands for it and its group of
    /// tied readings.
    fn add(&mut self, offered: &[(Offer, usize)], frames: u64) {
        self.frames += frames;
        let layers = by_layer(offered);
        self.tied_first += u64::from(first_group(&layers[0]).len() > 1) * frames;
        for (sum, n) in self.rank_readings.iter_mut().zip(in_ranks(&layers[0])) {
            *sum += n as u64 * frames;
        }
        self.add_standings(
            &offered.iter().map(|(o, group)| (o.verdicts, *group)).collect::<Vec<_>>(),
            frames,
        );
        for (layer, readings) in layers.iter().enumerate() {
            self.add_layer(layer, readings, frames);
        }
    }

    /// Adds where the doubtful whole readings of a list stand among the acceptable ones.
    fn add_standings(&mut self, readings: &[([Category; 3], usize)], frames: u64) {
        for standing in standings(readings).into_iter().flatten() {
            self.standing[standing.index()] += frames;
        }
        let (doubtful, acceptable) = ranked_against(readings);
        self.above_some += doubtful.0 * frames;
        self.acceptable_readings += acceptable.0 * frames;
        self.below_some += acceptable.1 * frames;
        self.doubtful_above_acceptable += acceptable.2 * frames;
        if let Some(further_down) = first_rank_doubtful(readings) {
            self.first_doubtful[usize::from(!further_down)] += frames;
        }
    }

    /// Adds the figures of one layer of a list, `readings` as `by_layer` gives them.
    fn add_layer(&mut self, layer: usize, readings: &[(bool, usize)], frames: u64) {
        let tied = first_group(readings);
        let firsts = tied.iter().filter(|r| r.0).count();
        self.chance_first[layer] += u64::from(firsts > 0 && firsts < tied.len()) * frames;
        let (acceptable, groups): (Vec<bool>, Vec<usize>) = readings.iter().copied().unzip();
        let Some(expected) = expected_order(&acceptable, &groups) else { return };
        let before = expected.rank_doubtful_before;
        self.rank_doubtful_before[layer] += before as u64 * frames;
        for (count, n) in self.rank_first[layer].iter_mut().zip(in_ranks(readings)) {
            *count += u64::from(before < n) * frames;
        }
        self.acceptable[layer] += frames;
        self.doubtful_before[layer] += expected.doubtful_before * frames as f64;
        for (count, share) in self.first[layer].iter_mut().zip(expected.first) {
            *count += share * frames as f64;
        }
    }
}

/// The first group of tied readings of a list.
fn first_group(readings: &[(bool, usize)]) -> &[(bool, usize)] {
    readings.chunk_by(|a, b| a.1 == b.1).next().unwrap_or(&[])
}

/// The order figures of one list, each its expected value over every order within the groups of tied readings.
#[derive(Debug, PartialEq)]
struct Expected {
    /// For each k from 1 to `FIRST_K`, the probability that a reading among the first k is acceptable.
    first: [f64; FIRST_K],
    /// The expected number of readings that are not acceptable before the first acceptable one.
    doubtful_before: f64,
    /// The readings in the ranks before the first rank that holds an acceptable reading, all doubtful.
    rank_doubtful_before: usize,
}

impl EqualCounts {
    /// Adds a frame offered `offered`, counted for each layer at the numbers `numbers` gives it, one for each k.
    fn add(&mut self, offered: &[(Offer, usize)], numbers: [[usize; FIRST_K]; 3]) {
        self.frames += 1;
        for (sum, n) in self.readings.iter_mut().zip(numbers[0]) {
            *sum += n.min(offered.len()) as u64;
        }
        for (layer, readings) in by_layer(offered).iter().enumerate() {
            let (acceptable, groups): (Vec<bool>, Vec<usize>) = readings.iter().copied().unzip();
            for (count, n) in self.first[layer].iter_mut().zip(numbers[layer]) {
                *count += chance_within(&acceptable, &groups, n);
            }
        }
    }
}

/// Returns the order figures of a list whose readings are acceptable where `acceptable` holds and fall in the groups
/// of tied readings `groups` (consecutive, numbered in order), or `None` where none is acceptable. Readings of
/// groups before the first group that holds an acceptable reading are all doubtful and all come first. In that group,
/// of n readings, m acceptable and p = n − m doubtful, with s of its places within the first k, the chance that none of
/// those s places holds an acceptable reading is C(p, s) / C(n, s); and each doubtful reading comes before every
/// acceptable one with chance 1 / (m + 1), so p / (m + 1) of them are expected before the first acceptable one.
fn expected_order(acceptable: &[bool], groups: &[usize]) -> Option<Expected> {
    let first = acceptable.iter().position(|&a| a)?;
    let start = groups.iter().position(|&g| g == groups[first]).expect("the group of an acceptable reading");
    let n = groups.iter().filter(|&&g| g == groups[first]).count();
    let m = (start..start + n).filter(|&i| acceptable[i]).count();
    let p = n - m;
    let first = std::array::from_fn(|index| chance_within(acceptable, groups, index + 1));
    Some(Expected {
        first,
        doubtful_before: start as f64 + p as f64 / (m + 1) as f64,
        rank_doubtful_before: start,
    })
}

/// The chance that a reading among the first `k` is acceptable, over every order within the groups of tied
/// readings, as `expected_order` computes it; 0 where none is acceptable.
fn chance_within(acceptable: &[bool], groups: &[usize], k: usize) -> f64 {
    let Some(first) = acceptable.iter().position(|&a| a) else { return 0.0 };
    let start = groups.iter().position(|&g| g == groups[first]).expect("the group of an acceptable reading");
    if k <= start {
        return 0.0;
    }
    let n = groups.iter().filter(|&&g| g == groups[first]).count();
    let p = n - (start..start + n).filter(|&i| acceptable[i]).count();
    let s = (k - start).min(n);
    1.0 - (0..s).map(|i| p.saturating_sub(i) as f64 / (n - i) as f64).product::<f64>()
}

/// Reports whether two runs offer the same readings, with the same verdicts, at every labelled frame of a piece,
/// whatever their order; `None` where either run's lists cannot be read.
pub fn same_offers(a: &OfferedLists, b: &OfferedLists) -> Option<bool> {
    let frames = |lists: &OfferedLists| -> Option<Vec<(usize, usize, Vec<String>)>> {
        let runs = lists.decode().ok()?;
        let sorted = |offers: &[Offer]| {
            let mut texts: Vec<String> = offers.iter().map(|o| format!("{o:?}")).collect();
            texts.sort();
            texts
        };
        Some(runs.iter().map(|run| (run.first, run.length, sorted(&run.offers))).collect())
    };
    let expand = |runs: &[(usize, usize, Vec<String>)]| -> Vec<(usize, usize)> {
        runs.iter()
            .enumerate()
            .flat_map(|(index, (first, length, _))| (*first..first + length).map(move |f| (f, index)))
            .collect()
    };
    let (a, b) = (frames(a)?, frames(b)?);
    let (a_frames, b_frames) = (expand(&a), expand(&b));
    Some(
        a_frames.len() == b_frames.len()
            && a_frames.iter().zip(&b_frames).all(|((fa, ia), (fb, ib))| fa == fb && a[*ia].2 == b[*ib].2),
    )
}

/// The readings of one list in order, each as the index of its best option and the group of tied readings of its first
/// option, where `numbers` gives the reading each offer is an option of and `groups` the group of tied readings each
/// offer falls in. The best option is the one judged best as a whole label, then on the chord, then on the key, as
/// `offered::readings::reading_options` chooses it. A reading stands in the group of its first option, the earliest
/// that any of its options falls in.
fn chosen(offers: &[Offer], numbers: Option<&[usize]>, groups: &[usize]) -> Vec<(usize, usize)> {
    let Some(numbers) = numbers.filter(|n| n.len() == offers.len()) else {
        return groups.iter().copied().take(offers.len()).enumerate().collect();
    };
    let rank = |[whole, key, chord]: [Category; 3]| (whole, chord, key);
    let mut readings: Vec<(usize, usize, usize)> = vec![];
    for (option, (&number, &group)) in numbers.iter().zip(groups).enumerate() {
        match readings.iter_mut().find(|(seen, _, _)| *seen == number) {
            Some((_, best, _)) if rank(offers[option].verdicts) < rank(offers[*best].verdicts) => {
                *best = option
            }
            Some(_) => {}
            None => readings.push((number, option, group)),
        }
    }
    readings.into_iter().map(|(_, option, group)| (option, group)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::pitch::tpc_from_name;
    use harmo::theory::chord::Chord;
    use harmo::theory::key::Key;

    const R: Category = Category::Right;
    const D: Category = Category::Defensible;
    const T: Category = Category::Tendency;
    const U: Category = Category::Unexplained;

    /// The reading of a major triad on `root` in the major key of `key`.
    fn offer_in(key: &str, root: &str, verdicts: [Category; 3]) -> Offer {
        let root = tpc_from_name(root).unwrap();
        let key = Key::parse(key, "major").unwrap();
        Offer { label: Label::new(key, None, Chord::new(root, Quality::Major), root), verdicts }
    }

    /// Readings in C of different chords, with their verdicts and groups.
    fn listed(readings: &[([Category; 3], usize)]) -> Vec<(Offer, usize)> {
        let roots = ["C", "D", "E", "F", "G", "A", "B"];
        readings.iter().zip(roots).map(|(&(v, group), root)| (offer_in("C", root, v), group)).collect()
    }

    /// Readings of different chords, each in a group of its own.
    fn ordered(verdicts: &[[Category; 3]]) -> Vec<(Offer, usize)> {
        listed(&verdicts.iter().enumerate().map(|(group, &v)| (v, group)).collect::<Vec<_>>())
    }

    #[test]
    fn a_chord_named_in_several_keys_counts_once() {
        let list = [
            (offer_in("C", "G", [U, U, U]), 0),
            (offer_in("G", "G", [U, U, U]), 1),
            (offer_in("C", "F", [R, R, R]), 2),
        ];
        let mut counts = OrderCounts::default();
        counts.add(&list, 1);
        assert_eq!(counts.first, [[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0]]);
        assert_eq!(counts.rank_first, [[0, 0, 1], [0, 0, 1], [0, 1, 1]]);
        assert_eq!(counts.doubtful_before, [2.0, 2.0, 1.0]);
        assert_eq!(counts.rank_doubtful_before, [2, 2, 1]);
    }

    #[test]
    fn a_chord_acceptable_in_one_key_is_acceptable_where_it_first_comes() {
        let list = [
            (offer_in("C", "G", [U, U, U]), 0),
            (offer_in("C", "F", [U, U, U]), 1),
            (offer_in("G", "G", [R, R, R]), 2),
        ];
        assert_eq!(by_layer(&list)[2], [(true, 0), (false, 1)]);
    }

    #[test]
    fn a_chord_over_another_bass_is_another_chord() {
        let mut inverted = offer_in("G", "G", [U, U, U]);
        inverted.label.inversion = 1;
        let list = [(offer_in("C", "G", [U, U, U]), 0), (inverted, 0)];
        assert_eq!(by_layer(&list)[2], [(false, 0), (false, 0)]);
    }

    #[test]
    fn readings_in_one_rank_are_level_when_counting_doubtful_above_acceptable() {
        // ranks: U | R U | R
        let list = [([U, R, U], 0), ([R, R, R], 1), ([U, R, U], 1), ([R, R, R], 2)];
        let (doubtful, acceptable) = ranked_against(&list);
        // doubtful above some acceptable: both; acceptable below some doubtful: the two acceptable readings
        // (rank 1 below rank 0; rank 2 below both); doubtful above an acceptable: 1 for the first, 2 for the second.
        assert_eq!(doubtful, (2, 2));
        assert_eq!(acceptable, (2, 2, 3));
        let level = [([U, R, U], 0), ([R, R, R], 0)];
        assert_eq!(ranked_against(&level), ((0, 1), (1, 0, 0)));
    }

    #[test]
    fn doubtful_readings_stand_above_level_with_and_below_the_first_acceptable_one() {
        let list = [([U, R, U], 0), ([T, R, U], 1), ([R, R, R], 1), ([U, R, U], 1), ([U, R, U], 2)];
        let [a, b, c, d, e] = standings(&list)[..] else { panic!() };
        assert_eq!(
            (a, b, c, d, e),
            (
                Some(Standing::Above),
                Some(Standing::Level),
                None,
                Some(Standing::Level),
                Some(Standing::Below)
            )
        );
        assert_eq!(standings(&[([U, R, U], 0)]), vec![Some(Standing::NoAcceptable)]);
    }

    #[test]
    fn a_first_rank_of_doubtful_readings_is_split_by_whether_an_acceptable_one_is_further_down() {
        assert_eq!(first_rank_doubtful(&[([U, R, U], 0), ([R, R, R], 1)]), Some(true));
        assert_eq!(first_rank_doubtful(&[([U, R, U], 0), ([T, R, U], 1)]), Some(false));
        assert_eq!(first_rank_doubtful(&[([U, R, U], 0), ([R, R, R], 0)]), None);
        assert_eq!(first_rank_doubtful(&[]), None);
        let mut counts = OrderCounts::default();
        counts.add(&listed(&[([U, R, U], 0), ([R, R, R], 1), ([U, R, U], 1)]), 3);
        assert_eq!((counts.standing, counts.first_doubtful), ([3, 3, 0, 0], [3, 0]));
    }

    #[test]
    fn an_acceptable_reading_second_counts_from_k_two() {
        let mut counts = OrderCounts::default();
        counts.add(&ordered(&[[U, R, U], [R, R, R]]), 2);
        assert_eq!(counts.first[0], [0.0, 2.0, 2.0]);
        assert_eq!(counts.first[1], [2.0, 2.0, 2.0]);
        assert_eq!(counts.doubtful_before, [2.0, 0.0, 2.0]);
        assert_eq!((counts.tied_first, counts.chance_first), (0, [0, 0, 0]));
    }

    #[test]
    fn a_moment_with_nothing_acceptable_counts_only_as_a_frame() {
        let mut counts = OrderCounts::default();
        counts.add(&ordered(&[[U, U, T]]), 1);
        assert_eq!(
            (counts.frames, counts.acceptable, counts.doubtful_before),
            (1, [0, 0, 0], [0.0, 0.0, 0.0])
        );
    }

    #[test]
    fn a_tied_first_group_counts_where_chance_decides_the_first() {
        let mut counts = OrderCounts::default();
        counts.add(&listed(&[([U, R, U], 0), ([R, R, U], 0), ([U, U, R], 1)]), 3);
        assert_eq!((counts.tied_first, counts.chance_first), (3, [3, 0, 0]));
        assert_eq!(counts.first[0], [1.5, 3.0, 3.0]);
        assert_eq!(counts.doubtful_before[0], 1.5);
    }

    #[test]
    fn ranks_count_the_readings_that_tie_together() {
        let mut counts = OrderCounts::default();
        counts.add(
            &listed(&[([U, R, U], 0), ([U, R, U], 0), ([R, R, R], 1), ([U, U, U], 2), ([R, R, R], 3)]),
            2,
        );
        assert_eq!(counts.rank_readings, [4, 6, 8]);
        assert_eq!(counts.rank_first, [[0, 2, 2], [2, 2, 2], [0, 2, 2]]);
        assert_eq!(counts.rank_doubtful_before, [4, 0, 4]);
    }

    #[test]
    fn another_run_counts_as_many_readings_as_these_ranks_hold() {
        let mut equal = EqualCounts::default();
        equal.add(&ordered(&[[U, U, U], [U, R, U], [R, R, R]]), [[2, 3, 5]; 3]);
        assert_eq!(equal.first[0], [0.0, 1.0, 1.0]);
        assert_eq!(equal.first[1], [1.0, 1.0, 1.0]);
        assert_eq!((equal.frames, equal.readings), (1, [2, 3, 3]));
    }

    #[test]
    fn readings_at_equal_numbers_follow_the_other_runs_ranks_frame_by_frame() {
        let lists = |runs: &[&str], ties: &[&str]| OfferedLists {
            readings: vec!["C: I|- C M 0".into(), "C: V|- G M 0".into()],
            runs: runs.iter().map(|r| r.to_string()).collect(),
            ties: Some(ties.iter().map(|t| t.to_string()).collect()),
            ..Default::default()
        };
        let scored = lists(&["0+2 1uuu,0rrr"], &[""]);
        let ranked = lists(&["0+1 0rrr,1uuu", "1+1 0rrr,1uuu"], &["2", ""]);
        let equal = OrderCounts::at_equal_numbers((&scored, Untied::Scored), &ranked, &[]).unwrap();
        assert_eq!(equal.first[0], [1.0, 2.0, 2.0]);
        assert_eq!(equal.readings, [3, 4, 4]);
    }

    /// Every order of the readings within their groups, each group's readings in every order.
    fn orders(groups: &[usize]) -> Vec<Vec<usize>> {
        fn permutations(items: &[usize]) -> Vec<Vec<usize>> {
            if items.len() <= 1 {
                return vec![items.to_vec()];
            }
            (0..items.len())
                .flat_map(|i| {
                    let mut rest = items.to_vec();
                    let first = rest.remove(i);
                    permutations(&rest).into_iter().map(move |mut p| {
                        p.insert(0, first);
                        p
                    })
                })
                .collect()
        }
        let mut all = vec![vec![]];
        let last = groups.last().map_or(0, |&g| g + 1);
        for group in 0..last {
            let members: Vec<usize> = (0..groups.len()).filter(|&i| groups[i] == group).collect();
            all = all
                .into_iter()
                .flat_map(|before: Vec<usize>| {
                    permutations(&members).into_iter().map(move |p| [before.clone(), p].concat())
                })
                .collect();
        }
        all
    }

    /// The exact expected figures agree with the mean over every order within the groups, for every list of up to
    /// six readings in every grouping.
    #[test]
    fn the_expected_figures_are_the_mean_over_every_order_within_the_groups() {
        for length in 1..=6usize {
            for cuts in 0..1u32 << (length - 1) {
                let groups: Vec<usize> =
                    (0..length).map(|i| (0..i).filter(|&j| cuts & (1 << j) != 0).count()).collect();
                for acceptable_set in 0..1u32 << length {
                    let acceptable: Vec<bool> = (0..length).map(|i| acceptable_set & (1 << i) != 0).collect();
                    let Some(expected) = expected_order(&acceptable, &groups) else {
                        assert_eq!(acceptable_set, 0);
                        continue;
                    };
                    let all = orders(&groups);
                    let mut mean =
                        Expected { first: [0.0; FIRST_K], doubtful_before: 0.0, rank_doubtful_before: 0 };
                    for order in &all {
                        let first = order.iter().position(|&i| acceptable[i]).expect("an acceptable reading");
                        mean.doubtful_before += first as f64;
                        mean.first.iter_mut().skip(first).for_each(|share| *share += 1.0);
                    }
                    let count = all.len() as f64;
                    for (exact, sum) in expected.first.iter().zip(mean.first) {
                        assert!((exact - sum / count).abs() < 1e-12, "{groups:?} {acceptable:?}");
                    }
                    assert!((expected.doubtful_before - mean.doubtful_before / count).abs() < 1e-12);
                }
            }
        }
    }

    #[test]
    fn a_reading_stands_in_the_group_of_its_first_option() {
        let c = tpc_from_name("C").unwrap();
        let label = Label::new(Key::parse("C", "major").unwrap(), None, Chord::new(c, Quality::Major), c);
        let offer = |verdicts| Offer { label, verdicts };
        let offers = [offer([U, U, U]), offer([R, R, R]), offer([R, R, R])];
        assert_eq!(readings(&offers, Some(&[0, 1, 0]), &[0, 1, 1]), vec![([R, R, R], 0), ([R, R, R], 1)]);
    }

    #[test]
    fn lists_saved_without_ties_are_read_as_assumed() {
        let mut lists = OfferedLists {
            readings: vec!["C: I|- C M 0".into(), "C: V|- G M 0".into()],
            runs: vec!["0+2 1uuu,0rrr".into()],
            ..Default::default()
        };
        let scored = OrderCounts::of_lists(&lists, &[], Untied::Scored).unwrap();
        assert_eq!((scored.first[0][0], scored.doubtful_before[0]), (0.0, 2.0));
        let unordered = OrderCounts::of_lists(&lists, &[], Untied::Unordered).unwrap();
        assert_eq!(
            (unordered.first[0][0], unordered.doubtful_before[0], unordered.tied_first),
            (1.0, 1.0, 2)
        );
        lists.ties = Some(vec![String::new()]);
        assert_eq!(OrderCounts::of_lists(&lists, &[], Untied::Unordered), Some(scored));
    }

    #[test]
    fn options_of_one_reading_count_once_with_the_best_verdict() {
        let c = tpc_from_name("C").unwrap();
        let label = Label::new(Key::parse("C", "major").unwrap(), None, Chord::new(c, Quality::Major), c);
        let offer = |verdicts| Offer { label, verdicts };
        let offers = [offer([U, U, U]), offer([T, R, U]), offer([D, R, D]), offer([R, R, R])];
        let readings = readings(&offers, Some(&[0, 1, 0, 2]), &[0, 1, 2, 3]);
        assert_eq!(readings, vec![([D, R, D], 0), ([T, R, U], 1), ([R, R, R], 3)]);
    }

    #[test]
    fn the_same_offers_in_another_order_are_the_same() {
        let lists = |runs: &[&str]| OfferedLists {
            readings: vec!["C: I|- C M 0".into(), "C: V|- G M 0".into()],
            runs: runs.iter().map(|r| r.to_string()).collect(),
            ..Default::default()
        };
        let a = lists(&["0+2 0rrr,1uuu"]);
        assert_eq!(same_offers(&a, &lists(&["0+1 1uuu,0rrr", "1+1 0rrr,1uuu"])), Some(true));
        assert_eq!(same_offers(&a, &lists(&["0+2 0rrr"])), Some(false));
        assert_eq!(same_offers(&a, &lists(&["0+3 0rrr,1uuu"])), Some(false));
    }
}
