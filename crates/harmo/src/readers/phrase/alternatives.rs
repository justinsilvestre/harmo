//! Finds the other placements of each phrase ending of a division that score nearly as well:
//! moving the ending to another candidate between its neighbors, or leaving it out.

use super::Alternative;
use super::division::Phrasing;
use super::repeats::heard_previous;

/// The most alternatives listed for one ending.
const MOST: usize = 3;

/// Returns, for each ending of `endings` (a division of the whole piece), the other placements whose
/// division scores within `margin` of it, closest first. The last ending, which ends the piece, has none.
pub fn alternatives(phrasing: &Phrasing, endings: &[usize], margin: f32) -> Vec<Vec<Alternative>> {
    let best = division_score(phrasing, endings);
    let near = |k: usize| {
        let mut found: Vec<Alternative> = placements(endings, k)
            .map(|placement| {
                let mut changed = endings.to_vec();
                match placement {
                    Some(index) => changed[k] = index,
                    None => {
                        changed.remove(k);
                    }
                }
                let slice = placement.map(|index| phrasing.candidates[index].slice);
                Alternative { slice, score_gap: best - division_score(phrasing, &changed) }
            })
            .filter(|alternative| alternative.score_gap <= margin)
            .collect();
        found.sort_by(|a, b| a.score_gap.total_cmp(&b.score_gap));
        found.truncate(MOST);
        found
    };
    (0..endings.len()).map(|k| if k + 1 == endings.len() { vec![] } else { near(k) }).collect()
}

/// The other placements of ending `k`: each candidate strictly between its neighbors, or none.
fn placements(endings: &[usize], k: usize) -> impl Iterator<Item = Option<usize>> + '_ {
    let first = if k == 0 { 0 } else { endings[k - 1] + 1 };
    (first..endings[k + 1]).filter(move |&index| index != endings[k]).map(Some).chain([None])
}

/// The score of a division of the whole piece, given its endings in order. Each phrase begins after the
/// ending heard last before its own (see `heard_previous`).
pub fn division_score(phrasing: &Phrasing, endings: &[usize]) -> f32 {
    let previous = heard_previous(phrasing.first_endings, phrasing.candidates, endings);
    let ending = |k: usize| previous[k].map(|j| endings[j]);
    let before = |k: usize| previous[k].map(&ending);
    (0..endings.len()).map(|k| phrasing.phrase_score(before(k), ending(k), endings[k])).sum()
}
