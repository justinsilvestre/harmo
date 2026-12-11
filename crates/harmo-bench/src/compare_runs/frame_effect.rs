//! What a change did to the readings offered at one frame, judged by the notions of the keep checks.

use crate::offered::lists::Offer;
use crate::practical::Category;
use serde::Serialize;

/// One effect of a change on the readings offered at a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    BestBetter,
    BestWorse,
    KeyBestBetter,
    KeyBestWorse,
    ChordBestBetter,
    ChordBestWorse,
    UnexplainedAlternativeRemoved,
    UnexplainedAlternativeAdded,
    AcceptableAlternativeGained,
    AcceptableAlternativeLost,
    OrderFixed,
    OrderBroken,
}

/// How a frame or a place fared overall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Helped,
    Hurt,
    Mixed,
    Neutral,
}

pub const GROUPS: [Group; 4] = [Group::Helped, Group::Hurt, Group::Mixed, Group::Neutral];

impl Effect {
    pub const ALL: [Effect; 12] = {
        use Effect::*;
        [
            BestBetter,
            BestWorse,
            KeyBestBetter,
            KeyBestWorse,
            ChordBestBetter,
            ChordBestWorse,
            UnexplainedAlternativeRemoved,
            UnexplainedAlternativeAdded,
            AcceptableAlternativeGained,
            AcceptableAlternativeLost,
            OrderFixed,
            OrderBroken,
        ]
    };

    pub fn is_good(self) -> bool {
        use Effect::*;
        matches!(
            self,
            BestBetter
                | KeyBestBetter
                | ChordBestBetter
                | UnexplainedAlternativeRemoved
                | AcceptableAlternativeGained
                | OrderFixed
        )
    }

    pub fn name(self) -> &'static str {
        use Effect::*;
        match self {
            BestBetter => "best better",
            BestWorse => "best worse",
            KeyBestBetter => "best key better",
            KeyBestWorse => "best key worse",
            ChordBestBetter => "best chord better",
            ChordBestWorse => "best chord worse",
            UnexplainedAlternativeRemoved => "unexplained alternative removed",
            UnexplainedAlternativeAdded => "unexplained alternative added",
            AcceptableAlternativeGained => "acceptable alternative gained",
            AcceptableAlternativeLost => "acceptable alternative lost",
            OrderFixed => "order fixed",
            OrderBroken => "order broken",
        }
    }
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Helped => "helped",
            Group::Hurt => "hurt",
            Group::Mixed => "mixed",
            Group::Neutral => "neutral",
        }
    }

    /// Helped if every effect is good, hurt if every effect is bad, mixed if some are each, and neutral if the
    /// readings changed without any effect.
    pub fn of(effects: &[Effect]) -> Group {
        let good = effects.iter().filter(|effect| effect.is_good()).count();
        match (good, effects.len() - good) {
            (0, 0) => Group::Neutral,
            (_, 0) => Group::Helped,
            (0, _) => Group::Hurt,
            _ => Group::Mixed,
        }
    }
}

/// The effects of a change at a frame, from the readings offered there before it to those offered after it.
pub fn effects(before: &[Offer], after: &[Offer]) -> Vec<Effect> {
    use Effect::*;
    let mut effects = vec![];
    for (layer, (better, worse)) in
        [(BestBetter, BestWorse), (KeyBestBetter, KeyBestWorse), (ChordBestBetter, ChordBestWorse)]
            .iter()
            .enumerate()
    {
        push_change(&mut effects, best(before, layer).cmp(&best(after, layer)), (*better, *worse));
    }
    let unexplained = |offers: &[Offer]| alternatives(offers).filter(|c| !c.is_acceptable()).count();
    let acceptable = |offers: &[Offer]| alternatives(offers).filter(|c| c.is_acceptable()).count();
    let fewer_unexplained = unexplained(after).cmp(&unexplained(before));
    push_change(
        &mut effects,
        fewer_unexplained,
        (UnexplainedAlternativeAdded, UnexplainedAlternativeRemoved),
    );
    let more_acceptable = acceptable(after).cmp(&acceptable(before));
    push_change(&mut effects, more_acceptable, (AcceptableAlternativeGained, AcceptableAlternativeLost));
    if is_misordered(before) && !is_misordered(after) && has_acceptable(after) {
        effects.push(OrderFixed);
    }
    if is_misordered(after) && !is_misordered(before) && has_acceptable(before) {
        effects.push(OrderBroken);
    }
    effects
}

/// Pushes the first effect when the ordering is `Greater`, the second when it is `Less`.
fn push_change(effects: &mut Vec<Effect>, ordering: std::cmp::Ordering, (greater, less): (Effect, Effect)) {
    match ordering {
        std::cmp::Ordering::Greater => effects.push(greater),
        std::cmp::Ordering::Less => effects.push(less),
        std::cmp::Ordering::Equal => {}
    }
}

/// The best verdict in one layer (whole, key, chord) among the offers, unexplained where nothing is offered.
fn best(offers: &[Offer], layer: usize) -> Category {
    offers.iter().map(|offer| offer.verdicts[layer]).min().unwrap_or(Category::Unexplained)
}

/// The verdicts on the whole label of the readings offered after the first.
fn alternatives(offers: &[Offer]) -> impl Iterator<Item = Category> + '_ {
    offers.iter().skip(1).map(|offer| offer.verdicts[0])
}

fn has_acceptable(offers: &[Offer]) -> bool {
    offers.iter().any(|offer| offer.verdicts[0].is_acceptable())
}

/// Reports whether an unexplained reading is listed ahead of an acceptable one, as the bench counts misordered frames.
fn is_misordered(offers: &[Offer]) -> bool {
    let first_unexplained = offers.iter().position(|offer| !offer.verdicts[0].is_acceptable());
    first_unexplained.is_some_and(|first| has_acceptable(&offers[first..]))
}
