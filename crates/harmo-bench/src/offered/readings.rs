//! The verdict on each reading offered at a frame, where several labels offered are options of one unsettled
//! reading (`harmo::offers::offered::by_states::unsettled`): such a reading names what is known and its options,
//! as "a chord on D, third not yet heard", so it counts once, with the verdict of its best option.

use crate::practical::tally::OfferedVerdict;

/// Returns the verdicts at each frame with the options of each reading taken together, given the place of the
/// reading each label offered is an option of. A reading takes the verdict of the option judged best as a whole
/// label, and of those, the best on the chord, then on the key, then the kind listed first, so that the verdict does
/// not depend on the order of the options; readings keep the order of their first option.
pub fn by_reading(verdicts: &[Vec<OfferedVerdict>], places: &[Vec<usize>]) -> Vec<Vec<OfferedVerdict>> {
    verdicts.iter().zip(places).map(|(verdicts, places)| frame_by_reading(verdicts, places)).collect()
}

fn frame_by_reading(verdicts: &[OfferedVerdict], places: &[usize]) -> Vec<OfferedVerdict> {
    let rank = |v: &OfferedVerdict| (v.kind.category(), v.chord, v.key, v.kind.index());
    let mut readings: Vec<(usize, OfferedVerdict)> = Vec::new();
    for (verdict, &place) in verdicts.iter().zip(places) {
        match readings.iter_mut().find(|(seen, _)| *seen == place) {
            Some((_, best)) if rank(verdict) < rank(best) => *best = *verdict,
            Some(_) => {}
            None => readings.push((place, *verdict)),
        }
    }
    readings.into_iter().map(|(_, verdict)| verdict).collect()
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
}
