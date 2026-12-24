//! The order check, judged between two runs moment by moment (docs/measures.md, "Keeping a change"): a run breaks
//! the order at a moment where it places an unexplained reading ahead of an acceptable one that the other run did
//! not place behind it, unless the acceptable reading is new and the unexplained one was already offered, since an
//! acceptable reading added behind a doubtful one leaves the earlier list as it was, with one good reading more.

use super::offered::lists::{ListRun, Offer, OfferedLists};
use std::collections::HashMap;

/// The labelled frames where `after` breaks the order against `before`, and where `before` breaks it against
/// `after`, over the frames both runs record; `None` where either run's lists cannot be read.
pub fn order_broken(after: &OfferedLists, before: &OfferedLists) -> Option<(u64, u64)> {
    let (after_runs, before_runs) = (after.decode().ok()?, before.decode().ok()?);
    let (after, before) = (frames(&after_runs), frames(&before_runs));
    let mut counts = (0, 0);
    for (frame, list) in &after {
        let Some(other) = before.get(frame) else { continue };
        counts.0 += breaks_order(list, other) as u64;
        counts.1 += breaks_order(other, list) as u64;
    }
    Some(counts)
}

fn frames(runs: &[ListRun]) -> HashMap<usize, &[Offer]> {
    runs.iter()
        .flat_map(|run| (run.first..run.first + run.length).map(move |f| (f, run.offers.as_slice())))
        .collect()
}

/// Reports whether `list` places an unexplained reading ahead of an acceptable one where `other` did not,
/// leaving out an acceptable reading that `other` lacks placed behind an unexplained one `other` already offers,
/// and moments where `other` offers nothing acceptable.
fn breaks_order(list: &[Offer], other: &[Offer]) -> bool {
    if !other.iter().any(is_acceptable) {
        return false;
    }
    let place = |offer: &Offer| other.iter().position(|o| o.label == offer.label);
    list.iter().enumerate().filter(|(_, offer)| !is_acceptable(offer)).any(|(i, doubtful)| {
        list[i + 1..].iter().filter(|offer| is_acceptable(offer)).any(|good| {
            let was_ahead = matches!((place(doubtful), place(good)), (Some(p), Some(g)) if p < g);
            let is_added_behind = place(good).is_none() && place(doubtful).is_some();
            !was_ahead && !is_added_behind
        })
    })
}

fn is_acceptable(offer: &Offer) -> bool {
    offer.verdicts[0].is_acceptable()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::practical::Category;
    use harmo::pitch::tpc_from_name;
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::Key;
    use harmo::theory::label::Label;

    fn offer(root: &str, category: Category) -> Offer {
        let key = Key::parse("C", "major").unwrap();
        let root = tpc_from_name(root).unwrap();
        Offer {
            label: Label::new(key, None, Chord::new(root, Quality::Major), root),
            verdicts: [category; 3],
        }
    }

    const R: Category = Category::Right;
    const U: Category = Category::Unexplained;

    #[test]
    fn an_acceptable_reading_appended_behind_an_unexplained_one_keeps_the_order() {
        let before = [offer("C", R), offer("D", U)];
        let after = [offer("C", R), offer("D", U), offer("G", R)];
        assert!(!breaks_order(&after, &before));
    }

    #[test]
    fn an_unexplained_reading_placed_ahead_of_an_acceptable_one_breaks_it() {
        let before = [offer("C", R), offer("G", R)];
        let after = [offer("C", R), offer("D", U), offer("G", R)];
        assert!(breaks_order(&after, &before));
    }

    #[test]
    fn an_acceptable_reading_moved_behind_an_unexplained_one_breaks_it() {
        let before = [offer("G", R), offer("D", U)];
        let after = [offer("D", U), offer("G", R)];
        assert!(breaks_order(&after, &before));
    }

    #[test]
    fn two_readings_added_doubtful_first_break_it() {
        let before = [offer("C", R)];
        let after = [offer("C", R), offer("D", U), offer("G", R)];
        assert!(breaks_order(&after, &before));
    }

    #[test]
    fn a_list_already_misordered_the_same_way_does_not_break_it() {
        let before = [offer("D", U), offer("G", R)];
        assert!(!breaks_order(&before, &before));
    }

    #[test]
    fn nothing_breaks_where_the_other_run_offers_nothing_acceptable() {
        let before = [offer("E", U)];
        let after = [offer("D", U), offer("G", R)];
        assert!(!breaks_order(&after, &before));
    }
}
