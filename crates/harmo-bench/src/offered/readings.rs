//! The verdict on each reading offered at a frame, where several labels offered are options of one unsettled
//! reading (`harmo::offers::offered::by_states::unsettled`): such a reading names what is known and its options,
//! as "a chord on D, third not yet heard", so it counts once, with the verdict of its best option.

use super::lists::Offer;
use crate::practical::tally::OfferedVerdict;

/// Returns the verdicts at each frame with the options of each reading taken together, given the place of the
/// reading each label offered is an option of. A reading takes the verdict of the option judged best as a whole
/// label, and of those, the best on the chord, then on the key, then the kind listed first, so that the verdict does
/// not depend on the order of the options; readings keep the order of their first option.
pub fn by_reading(verdicts: &[Vec<OfferedVerdict>], places: &[Vec<usize>]) -> Vec<Vec<OfferedVerdict>> {
    let frame = |(verdicts, places): (&Vec<OfferedVerdict>, &Vec<usize>)| {
        reading_options(verdicts, places).into_iter().map(|option| verdicts[option]).collect()
    };
    verdicts.iter().zip(places).map(frame).collect()
}

/// Returns, for each reading offered at a frame in order, the index of the option whose verdict it takes, as
/// `by_reading` chooses it. A frame that no expert labels has places but no verdicts, and so no reading to judge.
pub fn reading_options(verdicts: &[OfferedVerdict], places: &[usize]) -> Vec<usize> {
    let rank = |v: &OfferedVerdict| (v.kind.category(), v.chord, v.key, v.kind.index());
    best_of_each(&places[..places.len().min(verdicts.len())], |option| rank(&verdicts[option]))
}

/// Returns, for each reading that a saved run offers at a moment, the index of the option it is counted as. `numbers` gives the
/// reading that each offer belongs to (`OfferedLists::reading_numbers`), or `None` where each is a reading of its own.
pub fn saved_options(offers: &[Offer], numbers: Option<&[usize]>) -> Vec<usize> {
    let Some(numbers) = numbers else { return (0..offers.len()).collect() };
    best_of_each(numbers, |option| {
        let [whole, key, chord] = offers[option].verdicts;
        (whole, chord, key)
    })
}

/// Returns, for each reading in the order of their first options, the option ranked lowest, given the reading of each option.
fn best_of_each<R: Ord>(places: &[usize], rank: impl Fn(usize) -> R) -> Vec<usize> {
    let mut readings: Vec<(usize, usize)> = Vec::new();
    for (option, &place) in places.iter().enumerate() {
        match readings.iter_mut().find(|(seen, _)| *seen == place) {
            Some((_, best)) if rank(option) < rank(*best) => *best = option,
            Some(_) => {}
            None => readings.push((place, option)),
        }
    }
    readings.into_iter().map(|(_, option)| option).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::practical::{Category, Kind};

    const UNEXPLAINED: OfferedVerdict =
        OfferedVerdict { kind: Kind::UnexplainedChord, key: Category::Right, chord: Category::Unexplained };
    const DEFENSIBLE: OfferedVerdict =
        OfferedVerdict { kind: Kind::ChordBass, key: Category::Right, chord: Category::Defensible };

    #[test]
    fn options_of_one_reading_count_once_with_the_best_verdict() {
        let verdicts = vec![vec![UNEXPLAINED, DEFENSIBLE, UNEXPLAINED]];
        let places = vec![vec![0, 0, 1]];
        assert_eq!(by_reading(&verdicts, &places), vec![vec![DEFENSIBLE, UNEXPLAINED]]);
    }

    #[test]
    fn a_frame_without_verdicts_has_no_reading_to_judge() {
        assert_eq!(by_reading(&[vec![]], &[vec![0, 0]]), vec![Vec::<OfferedVerdict>::new()]);
    }
}
