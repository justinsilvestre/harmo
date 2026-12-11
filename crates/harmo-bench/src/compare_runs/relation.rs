//! The kind of difference between two runs' readings at a place, named by how each reading that changed differs
//! from the first reading of its list.

use crate::offered::lists::Offer;
use harmo::offers::label_relation::label_relation;
use harmo::theory::label::Label;

/// Names how the readings that one list has and the other lacks differ, such as `key: relative`.
///
/// A reading listed after the first is compared with the first reading of its own list; a reading listed first
/// is compared with the first reading of the other list. Where both lists hold the same readings, the kind is
/// `same readings, reordered` or `same readings, other verdicts`.
pub fn kinds_of_difference(before: &[Offer], after: &[Offer]) -> Vec<String> {
    let (old, new) = (labels(before), labels(after));
    let mut kinds: Vec<String> = changed(&new, &old).chain(changed(&old, &new)).collect();
    kinds.sort();
    kinds.dedup();
    if kinds.is_empty() {
        let kind = if old == new { "same readings, other verdicts" } else { "same readings, reordered" };
        kinds.push(kind.to_string());
    }
    kinds
}

fn labels(offers: &[Offer]) -> Vec<Label> {
    offers.iter().map(|offer| offer.label).collect()
}

/// The kinds of the readings of `list` that `other` lacks.
fn changed<'a>(list: &'a [Label], other: &'a [Label]) -> impl Iterator<Item = String> + 'a {
    let is_new = |label: &&Label| !other.contains(label);
    list.iter().enumerate().filter(move |(_, label)| is_new(label)).map(move |(rank, label)| {
        let reference = if rank == 0 { other.first() } else { list.first() };
        match reference {
            Some(reference) => {
                let (layer, relation) = label_relation(label, reference);
                format!("{layer}: {relation}")
            }
            None => "offered where nothing was".to_string(),
        }
    })
}
