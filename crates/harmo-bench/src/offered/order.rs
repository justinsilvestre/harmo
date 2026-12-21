//! The order figures (docs/measures.md, "The order of the readings offered"): how soon an acceptable reading comes
//! in the list offered at each moment, read from the lists a run saves (`offered::lists`), so that they can be
//! computed alike for this run and for any saved run, old ones included.
//!
//! Readings that the order does not tell apart (`harmo::offers::order::tied_groups`) stand in the search's order,
//! which expresses no preference, so each figure is its expected value over every order of the readings within each
//! group of tied readings, all equally likely, computed exactly.

use crate::offered::lists::{Offer, OfferedLists};
use crate::practical::Category;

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
/// that depends on the order within groups of tied readings is its expected value over those orders.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrderCounts {
    /// Labelled frames whose notes state a chord.
    pub frames: u64,
    /// For each layer (whole reading, key alone, chord alone) and each k from 1 to `FIRST_K`, the frames at which a
    /// reading among the first k offered is acceptable.
    pub first: [[f64; FIRST_K]; 3],
    /// For each layer, the frames at which some reading offered is acceptable.
    pub acceptable: [u64; 3],
    /// For each layer, the poor readings listed before the first acceptable one, summed over the frames at which
    /// some reading offered is acceptable.
    pub poor_before: [f64; 3],
    /// The frames at which the first group of tied readings holds more than one reading.
    pub tied_first: u64,
    /// For each layer, the frames at which the first group of tied readings holds both an acceptable reading and one
    /// that is not, so that chance decides whether the reading listed first is acceptable.
    pub chance_first: [u64; 3],
}

impl OrderCounts {
    /// Counts the order figures of a piece from its saved lists. `thin` says, for each frame, whether its notes state
    /// no chord; those frames are left out, as figure 1 leaves them out. `untied` says how lists saved without the
    /// groups of tied readings are read. Returns `None` where the lists are malformed.
    pub fn of_lists(lists: &OfferedLists, thin: &[bool], untied: Untied) -> Option<OrderCounts> {
        let runs = lists.decode().ok()?;
        let numbers = lists.reading_numbers().ok()?;
        let ties = lists.tie_groups().ok()?;
        let mut counts = OrderCounts::default();
        for (index, (run, numbers)) in runs.iter().zip(numbers).enumerate() {
            let groups = match (&ties, untied) {
                (Some(ties), _) => ties[index].clone(),
                (None, Untied::Scored) => (0..run.offers.len()).collect(),
                (None, Untied::Unordered) => vec![0; run.offers.len()],
            };
            let readings = readings(&run.offers, numbers.as_deref(), &groups);
            let stated =
                (run.first..run.first + run.length).filter(|&f| !thin.get(f).copied().unwrap_or(false));
            let frames = stated.count() as u64;
            if frames > 0 {
                counts.add(&readings, frames);
            }
        }
        Some(counts)
    }

    /// Adds `frames` frames offered the readings given, in order, each as its verdicts on the three layers and its
    /// group of tied readings.
    fn add(&mut self, readings: &[([Category; 3], usize)], frames: u64) {
        self.frames += frames;
        let first_group = readings.iter().take_while(|(_, group)| *group == readings[0].1).count();
        if first_group > 1 {
            self.tied_first += frames;
        }
        for layer in 0..3 {
            let acceptable: Vec<bool> = readings.iter().map(|(r, _)| r[layer].is_acceptable()).collect();
            let firsts = acceptable[..first_group].iter().filter(|&&a| a).count();
            if firsts > 0 && firsts < first_group {
                self.chance_first[layer] += frames;
            }
            let Some(expected) =
                expected_order(&acceptable, &readings.iter().map(|r| r.1).collect::<Vec<_>>())
            else {
                continue;
            };
            let frames_f = frames as f64;
            self.acceptable[layer] += frames;
            self.poor_before[layer] += expected.poor_before * frames_f;
            for (count, share) in self.first[layer].iter_mut().zip(expected.first) {
                *count += share * frames_f;
            }
        }
    }
}

/// The order figures of one list, each its expected value over every order within the groups of tied readings.
#[derive(Debug, PartialEq)]
struct Expected {
    /// For each k from 1 to `FIRST_K`, the probability that a reading among the first k is acceptable.
    first: [f64; FIRST_K],
    /// The expected number of readings that are not acceptable before the first acceptable one.
    poor_before: f64,
}

/// Returns the order figures of a list whose readings are acceptable where `acceptable` holds and fall in the groups
/// of tied readings `groups` (consecutive, numbered in order), or `None` where none is acceptable. Readings of
/// groups before the first group that holds an acceptable reading are all poor and all come first. In that group,
/// of n readings, m acceptable and p = n − m poor, with s of its places within the first k, the chance that none of
/// those s places holds an acceptable reading is C(p, s) / C(n, s); and each poor reading comes before every
/// acceptable one with chance 1 / (m + 1), so p / (m + 1) of them are expected before the first acceptable one.
fn expected_order(acceptable: &[bool], groups: &[usize]) -> Option<Expected> {
    let first = acceptable.iter().position(|&a| a)?;
    let group = groups[first];
    let start = groups.iter().position(|&g| g == group).expect("the group of an acceptable reading");
    let n = groups.iter().filter(|&&g| g == group).count();
    let m = (start..start + n).filter(|&i| acceptable[i]).count();
    let p = n - m;
    let first = std::array::from_fn(|index| {
        let k = index + 1;
        if k <= start {
            return 0.0;
        }
        let s = (k - start).min(n);
        let none = (0..s).map(|i| p.saturating_sub(i) as f64 / (n - i) as f64).product::<f64>();
        1.0 - none
    });
    Some(Expected { first, poor_before: start as f64 + p as f64 / (m + 1) as f64 })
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

/// The readings of one list in order, each with the verdicts of its best option and the group of tied readings of
/// its first option, where `numbers` gives the reading each offer is an option of and `groups` the group of tied
/// readings each offer falls in. The best option is the one judged best as a whole label, then on the chord, then on
/// the key, as `offered::readings::reading_options` chooses it. A reading stands in the group of its first option,
/// the earliest that any of its options falls in.
fn readings(offers: &[Offer], numbers: Option<&[usize]>, groups: &[usize]) -> Vec<([Category; 3], usize)> {
    let Some(numbers) = numbers.filter(|n| n.len() == offers.len()) else {
        return offers.iter().zip(groups).map(|(o, &group)| (o.verdicts, group)).collect();
    };
    let rank = |[whole, key, chord]: [Category; 3]| (whole, chord, key);
    let mut readings: Vec<(usize, [Category; 3], usize)> = vec![];
    for ((offer, &number), &group) in offers.iter().zip(numbers).zip(groups) {
        match readings.iter_mut().find(|(seen, _, _)| *seen == number) {
            Some((_, best, _)) if rank(offer.verdicts) < rank(*best) => *best = offer.verdicts,
            Some(_) => {}
            None => readings.push((number, offer.verdicts, group)),
        }
    }
    readings.into_iter().map(|(_, verdicts, group)| (verdicts, group)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Category = Category::Right;
    const D: Category = Category::Defensible;
    const T: Category = Category::Tendency;
    const U: Category = Category::Unexplained;

    /// Each reading in a group of its own.
    fn ordered(verdicts: &[[Category; 3]]) -> Vec<([Category; 3], usize)> {
        verdicts.iter().enumerate().map(|(group, &v)| (v, group)).collect()
    }

    #[test]
    fn an_acceptable_reading_second_counts_from_k_two() {
        let mut counts = OrderCounts::default();
        counts.add(&ordered(&[[U, R, U], [R, R, R]]), 2);
        assert_eq!(counts.first[0], [0.0, 2.0, 2.0]);
        assert_eq!(counts.first[1], [2.0, 2.0, 2.0]);
        assert_eq!(counts.poor_before, [2.0, 0.0, 2.0]);
        assert_eq!((counts.tied_first, counts.chance_first), (0, [0, 0, 0]));
    }

    #[test]
    fn a_moment_with_nothing_acceptable_counts_only_as_a_frame() {
        let mut counts = OrderCounts::default();
        counts.add(&ordered(&[[U, U, T]]), 1);
        assert_eq!((counts.frames, counts.acceptable, counts.poor_before), (1, [0, 0, 0], [0.0, 0.0, 0.0]));
    }

    #[test]
    fn a_tied_first_group_counts_where_chance_decides_the_first() {
        let mut counts = OrderCounts::default();
        counts.add(&[([U, R, U], 0), ([R, R, U], 0), ([U, U, R], 1)], 3);
        assert_eq!((counts.tied_first, counts.chance_first), (3, [3, 0, 0]));
        assert_eq!(counts.first[0], [1.5, 3.0, 3.0]);
        assert_eq!(counts.poor_before[0], 1.5);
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
                    let mut mean = Expected { first: [0.0; FIRST_K], poor_before: 0.0 };
                    for order in &all {
                        let first = order.iter().position(|&i| acceptable[i]).expect("an acceptable reading");
                        mean.poor_before += first as f64;
                        mean.first.iter_mut().skip(first).for_each(|share| *share += 1.0);
                    }
                    let count = all.len() as f64;
                    for (exact, sum) in expected.first.iter().zip(mean.first) {
                        assert!((exact - sum / count).abs() < 1e-12, "{groups:?} {acceptable:?}");
                    }
                    assert!((expected.poor_before - mean.poor_before / count).abs() < 1e-12);
                }
            }
        }
    }

    #[test]
    fn a_reading_stands_in_the_group_of_its_first_option() {
        use harmo::pitch::tpc_from_name;
        use harmo::theory::{chord::Chord, chord::Quality, key::Key, label::Label};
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
            options: vec![],
            ties: None,
        };
        let scored = OrderCounts::of_lists(&lists, &[], Untied::Scored).unwrap();
        assert_eq!((scored.first[0][0], scored.poor_before[0]), (0.0, 2.0));
        let unordered = OrderCounts::of_lists(&lists, &[], Untied::Unordered).unwrap();
        assert_eq!((unordered.first[0][0], unordered.poor_before[0], unordered.tied_first), (1.0, 1.0, 2));
        lists.ties = Some(vec![String::new()]);
        assert_eq!(OrderCounts::of_lists(&lists, &[], Untied::Unordered), Some(scored));
    }

    #[test]
    fn options_of_one_reading_count_once_with_the_best_verdict() {
        use harmo::pitch::tpc_from_name;
        use harmo::theory::{chord::Chord, chord::Quality, key::Key, label::Label};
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
            options: vec![],
            ties: None,
        };
        let a = lists(&["0+2 0rrr,1uuu"]);
        assert_eq!(same_offers(&a, &lists(&["0+1 1uuu,0rrr", "1+1 0rrr,1uuu"])), Some(true));
        assert_eq!(same_offers(&a, &lists(&["0+2 0rrr"])), Some(false));
        assert_eq!(same_offers(&a, &lists(&["0+3 0rrr,1uuu"])), Some(false));
    }
}
