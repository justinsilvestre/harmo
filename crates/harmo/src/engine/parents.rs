//! Which hypotheses a new reading opens after, and at which level of detail the new segment is held.

pub mod by_state;
pub mod hearing;
pub mod seventh;

use super::chord::hooks::{Rival, RivalKind};
use super::merged::Merged;
use super::moment::Moment;
use super::ruleset::RuleSet;
use super::search::{Config, DetailConfig};
use crate::engine::parents::hearing::HearingParents;
use crate::engine::search::exits::{Exits, Predecessor, best_of};
use crate::engine::search::proposals::{LayerScores, Opening};
use std::ops::Range;

/// Where a hypothesis is held: in the beam, or beside it at another level of detail
/// (see `search::DetailConfig`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Level {
    Beam,
    Detail,
}

/// A hypothesis that a new reading opens after, by its position among the exits,
/// with what opening after it costs beyond its lead-in and the level at which the new segment is held.
#[derive(Clone, Copy)]
pub struct Parent {
    pub position: usize,
    pub cost: f32,
    pub level: Level,
}

impl Exits {
    /// Finds the hypotheses that a new reading opens after, best first within each level:
    /// - among the beam's hypotheses, the one that leads into it best;
    ///   for each rival hook that puts that hypothesis's last segment in a group,
    ///   the best one whose last segment is another member of the group, its lead-in lowered by that member's cost;
    ///   and the best one whose last segment is in another key than the best's;
    /// - among the hypotheses held at another level of detail, the same, except that rivals of the `Detail` kind
    ///   and the parent in another key are left out.
    ///
    /// With `Config::hearing_parent_margin`, each level also gains the parents that `HearingParents::add` finds.
    ///
    /// Only hypotheses after which the admission hooks let the reading open are parents.
    ///
    /// A new segment opened after a rival of the `Detail` kind or after the parent in another key
    /// is held at another level of detail, unless no hypotheses are held there
    /// (`DetailConfig::width` of zero), when it joins the beam.
    pub fn predecessors(
        &self,
        opening: &Opening,
        moment: &Moment,
        rules: &RuleSet,
        config: &Config,
    ) -> Vec<Predecessor> {
        self.predecessors_merging(opening, moment, rules, config).into_iter().map(|(p, _)| p).collect()
    }

    /// Finds the parents as `predecessors` does, each with the hearings merged into the new segment opened
    /// after it: for the best parent at each level, with `Config::merged_margin`, the best hypothesis at that
    /// level for each other hearing of the recent music that no parent holds, whose lead-in falls within the
    /// margin of the best parent's, or at any standing in the search that holds a listener state (see `merged`);
    /// none for the other parents.
    pub fn predecessors_merging(
        &self,
        opening: &Opening,
        moment: &Moment,
        rules: &RuleSet,
        config: &Config,
    ) -> Vec<(Predecessor, Vec<Merged>)> {
        let lead_in = |position: usize| self.lead_in(position, opening, moment, rules);
        let scored: Vec<Predecessor> = (0..self.keys.len()).map(lead_in).collect();
        let hearing = HearingParents::of(self, opening, config);
        let (beam, detail) = (0..self.detail_start, self.detail_start..self.keys.len());
        let mut found = self.parents_among(&scored, beam.clone(), Level::Beam, config);
        hearing.add(&scored, beam.clone(), &mut found);
        let mut beside = self.parents_among(&scored, detail.clone(), Level::Detail, config);
        hearing.add(&scored, detail.clone(), &mut beside);
        // In the search that holds a listener state, every hearing merged is kept as a past, whatever its standing:
        // score orders the pasts but decides none of them (docs/design/listener-state.md, principle 5).
        let margin = if config.listener_state { f32::INFINITY } else { config.merged_margin };
        let merged_beam = self.merged_into(&scored, beam, &found, margin);
        let merged_detail = self.merged_into(&scored, detail, &beside, margin);
        let mut merged: Vec<Vec<Merged>> = vec![Vec::new(); found.len() + beside.len()];
        if !found.is_empty() {
            merged[0] = merged_beam;
        }
        if !beside.is_empty() {
            merged[found.len()] = merged_detail;
        }
        found.extend(beside);
        let charged = |parent: Parent| {
            let score = scored[parent.position].score;
            crate::engine::unscored::touched("rival chord cost");
            let score = LayerScores { chord: score.chord - parent.cost, ..score };
            Predecessor { score, level: parent.level, ..scored[parent.position] }
        };
        // A parent that does not admit the reading leads into it at minus infinity, and is found only
        // where no hypothesis at its level admits it.
        let admitted = |(parent, _): &(Predecessor, Vec<Merged>)| parent.score.total().is_finite();
        found.into_iter().map(charged).zip(merged).filter(admitted).collect()
    }

    /// Returns the hearings merged into the new segment opened after the first of `parents`, among the exits
    /// at `positions`: the best exit of each other fingerprint of the recent music (`Exits::histories`) than the
    /// parents', whose lead-in falls no more than `margin` below the first parent's, best first.
    fn merged_into(
        &self,
        scored: &[Predecessor],
        positions: Range<usize>,
        parents: &[Parent],
        margin: f32,
    ) -> Vec<Merged> {
        let Some(first) = parents.first() else { return vec![] };
        if margin <= 0.0 || self.histories.is_empty() {
            return vec![];
        }
        crate::engine::unscored::touched("merged within margin");
        let best = scored[first.position].score.total();
        let mut prints: Vec<u64> = parents.iter().map(|p| self.histories[scored[p.position].exit]).collect();
        let spans = self.spans.get(scored[first.position].exit).copied();
        let same_spans = |i: usize| spans.is_none_or(|s| self.spans[scored[i].exit] == s);
        let mut order: Vec<usize> = positions.filter(|&i| best - scored[i].score.total() <= margin).collect();
        order.sort_by(|&a, &b| scored[b].score.total().total_cmp(&scored[a].score.total()));
        let mut merged = Vec::new();
        for position in order {
            let exit = &self.keys[scored[position].exit];
            let print = self.histories[scored[position].exit];
            if exit.hypothesis == super::model::KeyHypothesisId::NONE
                || prints.contains(&print)
                || !same_spans(position)
            {
                continue;
            }
            prints.push(print);
            let deficit = (best - scored[position].score.total()).max(0.0);
            merged.push(Merged { hypothesis: exit.hypothesis, deficit });
        }
        merged
    }

    /// Finds the parents among the exits at `positions`, which are held at `level`.
    fn parents_among(
        &self,
        scored: &[Predecessor],
        positions: Range<usize>,
        level: Level,
        config: &Config,
    ) -> Vec<Parent> {
        let follows = |p: &Predecessor| self.chords[self.keys[p.exit].chord_exit].follows_bass;
        let best_in = |filter: &dyn Fn(&usize) -> bool| {
            best_of(scored, &mut positions.clone().filter(filter), &follows)
        };
        let Some(best) = best_in(&|_| true) else {
            return vec![];
        };
        let mut found = vec![Parent { position: best, cost: 0.0, level }];
        // Rivals of the `Reading` kind come first, so that a hypothesis that is the best rival
        // of both kinds stays a parent at the level of the best parent, and is not held only beside it.
        let best_rivals = self.rivals_of(scored[best].exit).iter().enumerate();
        let mut best_rivals: Vec<(usize, Rival)> =
            best_rivals.filter_map(|(r, b)| b.map(|b| (r, b))).collect();
        best_rivals.sort_by_key(|(_, b)| b.kind == RivalKind::Detail);
        for (rule, best_rival) in best_rivals {
            let Some(rival_level) = rival_level(best_rival.kind, level, &config.detail) else {
                continue;
            };
            let rival = |i: usize| self.rivals_of(scored[i].exit)[rule];
            let is_rival = |i: &usize| rival(*i).is_some_and(|r| r.is_rival_of(best_rival));
            let is_new = |i: &usize| !found.iter().any(|p| p.position == *i);
            if let Some(position) = best_in(&is_rival).filter(is_new) {
                crate::engine::unscored::touched("rival chord cost");
                let cost = rival(position).map_or(0.0, |r| r.cost);
                found.push(Parent { position, cost, level: rival_level });
            }
        }
        self.add_key_parents(scored, positions.clone(), &mut found, config);
        self.add_seventh_parents(scored, positions, &mut found, config);
        found
    }

    /// Adds to the parents among the exits at `positions` the best hypothesis whose last segment is in
    /// another key than the best parent's, its new segment held as after a rival of the `Detail` kind.
    fn add_key_parents(
        &self,
        scored: &[Predecessor],
        positions: Range<usize>,
        found: &mut Vec<Parent>,
        config: &Config,
    ) {
        let Some(level) = rival_level(RivalKind::Detail, found[0].level, &config.detail) else {
            return;
        };
        let follows = |p: &Predecessor| self.chords[self.keys[p.exit].chord_exit].follows_bass;
        let key_of = |i: usize| self.keys[scored[i].exit].segment.as_ref().map(|s| s.function.key);
        let best_key = key_of(found[0].position);
        let in_new_key = |i: &usize| key_of(*i) != best_key;
        let Some(parent) = best_of(scored, &mut positions.clone().filter(in_new_key), &follows) else {
            return;
        };
        let is_found = |p: &Parent| p.position == parent && p.level == level;
        if !found.iter().any(is_found) {
            found.push(Parent { position: parent, cost: 0.0, level });
        }
    }
}

/// Where the parents a new reading opens after are chosen.
pub const PARENTS_CODE: &str = concat!(file!(), ":", line!());

/// Returns the level at which a hypothesis that follows a rival, or a parent in another key, of the given kind
/// is held, when the hypothesis it opens after or extends is held at `level`,
/// or `None` if no hypothesis follows it: a hypothesis held at another level of detail
/// opens no segment after a rival of the `Detail` kind.
pub fn rival_level(kind: RivalKind, level: Level, detail: &DetailConfig) -> Option<Level> {
    let holds_detail = detail.width > 0;
    match (kind, level) {
        (RivalKind::Reading, _) => Some(level),
        (RivalKind::Detail, _) if !holds_detail => Some(level),
        (RivalKind::Detail, Level::Beam) => Some(Level::Detail),
        (RivalKind::Detail, Level::Detail) => None,
    }
}
