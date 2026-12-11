//! Where a piece's two experts disagree at a place, whether each one's reading is offered before and after the
//! change, and the filter that keeps the places with a given effect.

use super::frame_effect::Effect;
use super::places::Place;
use crate::offered::lists::Offer;
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;
use std::collections::HashMap;

/// The labels of a piece's main and second expert at each frame.
pub type ExpertLabels = HashMap<String, [Vec<Option<Label>>; 2]>;

/// The experts' readings at a place where they disagree, and whether each is offered (exactly) before and after.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpertViews {
    /// The main expert's reading and the second's, at the first frame of the place where they disagree.
    pub labels: [Label; 2],
    /// The frames of the place where both experts label and disagree.
    pub frames: usize,
    pub before: [bool; 2],
    pub after: [bool; 2],
}

impl ExpertViews {
    /// Both views offered before the change and not after it.
    pub fn both_lost(&self) -> bool {
        self.before == [true; 2] && self.after != [true; 2]
    }

    /// Both views offered after the change and not before it.
    pub fn both_gained(&self) -> bool {
        self.after == [true; 2] && self.before != [true; 2]
    }
}

/// The experts' views at a place, where the piece has two experts and they disagree at some frame of it.
pub fn views_at(place: &Place, experts: &ExpertLabels) -> Option<ExpertViews> {
    let [main, second] = experts.get(&place.piece)?;
    let at = |labels: &[Option<Label>], frame: usize| labels.get(frame).copied().flatten();
    let disagreeing: Vec<[Label; 2]> = (place.first..place.first + place.length)
        .filter_map(|frame| Some([at(main, frame)?, at(second, frame)?]))
        .filter(|[a, b]| !is_exact_match(a, b))
        .collect();
    let labels = *disagreeing.first()?;
    let offered =
        |offers: &[Offer]| labels.map(|label| offers.iter().any(|o| is_exact_match(&o.label, &label)));
    Some(ExpertViews {
        labels,
        frames: disagreeing.len(),
        before: offered(&place.before),
        after: offered(&place.after),
    })
}

/// A filter on places by effect: one of `Effect`'s names, with dashes for spaces, or `both-views-lost` or
/// `both-views-gained`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectFilter {
    Effect(Effect),
    BothViewsLost,
    BothViewsGained,
}

impl EffectFilter {
    pub fn parse(name: &str) -> Result<EffectFilter, String> {
        let wanted = name.replace('-', " ");
        if let Some(effect) = Effect::ALL.iter().find(|effect| effect.name() == wanted) {
            return Ok(EffectFilter::Effect(*effect));
        }
        match name {
            "both-views-lost" => Ok(EffectFilter::BothViewsLost),
            "both-views-gained" => Ok(EffectFilter::BothViewsGained),
            _ => {
                let mut names: Vec<String> = Effect::ALL.iter().map(|e| e.name().replace(' ', "-")).collect();
                names.extend(["both-views-lost".into(), "both-views-gained".into()]);
                Err(format!("--effect {name} is not one of: {}", names.join(", ")))
            }
        }
    }

    pub fn keeps(self, place: &Place, experts: &ExpertLabels) -> bool {
        match self {
            EffectFilter::Effect(effect) => place.effects.contains(&effect),
            EffectFilter::BothViewsLost => views_at(place, experts).is_some_and(|views| views.both_lost()),
            EffectFilter::BothViewsGained => {
                views_at(place, experts).is_some_and(|views| views.both_gained())
            }
        }
    }
}
