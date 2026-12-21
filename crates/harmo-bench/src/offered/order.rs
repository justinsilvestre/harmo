//! The order figures (docs/measures.md, "The order of the readings offered"): how soon an acceptable reading comes
//! in the list offered at each moment, read from the lists a run saves (`offered::lists`), so that they can be
//! computed alike for this run and for any saved run, old ones included.

use crate::offered::lists::{Offer, OfferedLists};
use crate::practical::Category;

/// The longest beginning of the list judged: the figures are given for the first 1, 2 and 3 readings offered.
pub const FIRST_K: usize = 3;

/// The counts behind the order figures of one piece, over its labelled frames whose notes state a chord.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrderCounts {
    /// Labelled frames whose notes state a chord.
    pub frames: u64,
    /// For each layer (whole reading, key alone, chord alone) and each k from 1 to `FIRST_K`, the frames at which a
    /// reading among the first k offered is acceptable.
    pub first: [[u64; FIRST_K]; 3],
    /// For each layer, the frames at which some reading offered is acceptable.
    pub acceptable: [u64; 3],
    /// For each layer, the poor readings listed before the first acceptable one, summed over the frames at which
    /// some reading offered is acceptable.
    pub poor_before: [u64; 3],
}

impl OrderCounts {
    /// Counts the order figures of a piece from its saved lists. `thin` says, for each frame, whether its notes state
    /// no chord; those frames are left out, as figure 1 leaves them out. Returns `None` where the lists are malformed.
    pub fn of_lists(lists: &OfferedLists, thin: &[bool]) -> Option<OrderCounts> {
        let runs = lists.decode().ok()?;
        let numbers = lists.reading_numbers().ok()?;
        let mut counts = OrderCounts::default();
        for (run, numbers) in runs.iter().zip(numbers) {
            let readings = readings(&run.offers, numbers.as_deref());
            let stated =
                (run.first..run.first + run.length).filter(|&f| !thin.get(f).copied().unwrap_or(false));
            let frames = stated.count() as u64;
            if frames > 0 {
                counts.add(&readings, frames);
            }
        }
        Some(counts)
    }

    /// Adds `frames` frames offered the readings given, in order, each as its verdicts on the three layers.
    fn add(&mut self, readings: &[[Category; 3]], frames: u64) {
        self.frames += frames;
        for layer in 0..3 {
            let Some(first) = readings.iter().position(|r| r[layer].is_acceptable()) else {
                continue;
            };
            self.acceptable[layer] += frames;
            self.poor_before[layer] += first as u64 * frames;
            self.first[layer].iter_mut().skip(first).for_each(|count| *count += frames);
        }
    }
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

/// The readings of one list in order, each with the verdicts of its best option, where `numbers` gives the reading
/// each offer is an option of. The best option is the one judged best as a whole label, then on the chord, then on
/// the key, as `offered::readings::reading_options` chooses it.
fn readings(offers: &[Offer], numbers: Option<&[usize]>) -> Vec<[Category; 3]> {
    let Some(numbers) = numbers.filter(|n| n.len() == offers.len()) else {
        return offers.iter().map(|o| o.verdicts).collect();
    };
    let rank = |[whole, key, chord]: [Category; 3]| (whole, chord, key);
    let mut readings: Vec<(usize, [Category; 3])> = vec![];
    for (offer, &number) in offers.iter().zip(numbers) {
        match readings.iter_mut().find(|(seen, _)| *seen == number) {
            Some((_, best)) if rank(offer.verdicts) < rank(*best) => *best = offer.verdicts,
            Some(_) => {}
            None => readings.push((number, offer.verdicts)),
        }
    }
    readings.into_iter().map(|(_, verdicts)| verdicts).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Category = Category::Right;
    const D: Category = Category::Defensible;
    const T: Category = Category::Tendency;
    const U: Category = Category::Unexplained;

    #[test]
    fn an_acceptable_reading_second_counts_from_k_two() {
        let mut counts = OrderCounts::default();
        counts.add(&[[U, R, U], [R, R, R]], 2);
        assert_eq!(counts.first[0], [0, 2, 2]);
        assert_eq!(counts.first[1], [2, 2, 2]);
        assert_eq!(counts.poor_before, [2, 0, 2]);
    }

    #[test]
    fn a_moment_with_nothing_acceptable_counts_only_as_a_frame() {
        let mut counts = OrderCounts::default();
        counts.add(&[[U, U, T]], 1);
        assert_eq!((counts.frames, counts.acceptable, counts.poor_before), (1, [0, 0, 0], [0, 0, 0]));
    }

    #[test]
    fn options_of_one_reading_count_once_with_the_best_verdict() {
        use harmo::pitch::tpc_from_name;
        use harmo::theory::{chord::Chord, chord::Quality, key::Key, label::Label};
        let c = tpc_from_name("C").unwrap();
        let label = Label::new(Key::parse("C", "major").unwrap(), None, Chord::new(c, Quality::Major), c);
        let offer = |verdicts| Offer { label, verdicts };
        let offers = [offer([U, U, U]), offer([T, R, U]), offer([D, R, D]), offer([R, R, R])];
        assert_eq!(readings(&offers, Some(&[0, 1, 0, 2])), vec![[D, R, D], [T, R, U], [R, R, R]]);
    }

    #[test]
    fn the_same_offers_in_another_order_are_the_same() {
        let lists = |runs: &[&str]| OfferedLists {
            readings: vec!["C: I|- C M 0".into(), "C: V|- G M 0".into()],
            runs: runs.iter().map(|r| r.to_string()).collect(),
            options: vec![],
        };
        let a = lists(&["0+2 0rrr,1uuu"]);
        assert_eq!(same_offers(&a, &lists(&["0+1 1uuu,0rrr", "1+1 0rrr,1uuu"])), Some(true));
        assert_eq!(same_offers(&a, &lists(&["0+2 0rrr"])), Some(false));
        assert_eq!(same_offers(&a, &lists(&["0+3 0rrr,1uuu"])), Some(false));
    }
}
