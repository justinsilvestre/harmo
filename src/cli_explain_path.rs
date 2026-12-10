//! `explain --path`: the interpretation that holds a reading beside the interpretation ranked first, to see
//! where the gap between them opens: the gap after each slice from the moment until the readings are offered,
//! with the rules whose shares changed most, then the two interpretations segment by segment from where
//! they part, with each segment's share of the gap by rule.

use crate::bench::frames::FRAME;
use crate::bench::offer_pool::OfferPool;
use crate::cli_explain_moment::{Moment, best_holder};
use crate::compare_runs::position::place_of;
use crate::engine::history::segment_at;
use crate::engine::model::KeyHypothesisId;
use crate::engine::path::segments_of;
use crate::engine::trace::{trace_opening, trace_segment};
use crate::heard::{Heard, lagged_slice};
use crate::theory::label::Label;
use std::collections::BTreeMap;

/// The most rules named for each change of the gap and each segment.
const NAMED_RULES: usize = 3;
/// The smallest change in a rule's share, or in the gap, worth a line.
const SHOWN_CHANGE: f32 = 0.05;

/// Each rule's share of a gap, positive where it favours the interpretation ranked first.
type Shares = BTreeMap<&'static str, f32>;

/// How the two interpretations of the segment table end.
#[derive(Clone, Copy, PartialEq)]
enum Ending {
    /// Both last segments are still open, so their close rules have not scored yet.
    Open,
    /// The first's path moved on to the new segment that this hypothesis begins, which the holder did not
    /// begin, so both last segments are closed.
    Opens(KeyHypothesisId),
}

impl Moment<'_> {
    /// Writes the path report for the reading that `holds` accepts, from the last slice up to the one the
    /// readings are offered after at which an interpretation holds it, or `None` if none ever does.
    pub fn path_report(&self, holds: &dyn Fn(&Label) -> bool) -> Option<Vec<String>> {
        let (analysis, slices) = (&self.search.analysis, &self.search.slices);
        let until = lagged_slice(slices, self.at, self.search.config.offer_lag);
        let holder_at = |slice: usize| {
            let heard = Heard::through(analysis, slices, self.at, slice);
            let pool = OfferPool::heard(&heard)?;
            let wanted =
                |h: KeyHypothesisId| segment_at(analysis, h, self.at).is_some_and(|s| holds(&s.label()));
            let (holder, rank) = best_holder(&heard, &pool.hypotheses, &wanted)?;
            let first = pool.hypotheses[0];
            Some((first, holder, rank, heard.score(first) - heard.score(holder)))
        };
        let last = (self.at..=until).rev().find(|&slice| holder_at(slice).is_some())?;
        let mut lines = vec![
            "PATH (rules as ids; shares positive where they favour the interpretation ranked first)"
                .to_string(),
        ];
        lines.push(
            "The gap below the interpretation ranked first after each slice, and the rules that moved it:"
                .into(),
        );
        let mut previous: Option<(f32, Shares)> = None;
        for (slice, heard) in slices.iter().enumerate().take(last + 1).skip(self.at) {
            let Some((first, holder, rank, gap)) = holder_at(slice) else { continue };
            let shares = self.shares(first, holder);
            let moved = previous.as_ref().map_or(f32::INFINITY, |(before, _)| (gap - before).abs());
            if moved >= SHOWN_CHANGE {
                let changes =
                    previous.as_ref().map_or(String::new(), |(_, before)| changed_rules(before, &shares));
                let place = self.beat_place(heard.start);
                lines.push(format!("  after {place:<10} {gap:>7.2} below, ranked {rank:<3} {changes}"));
            }
            previous = Some((gap, shares));
        }
        let (first, holder, _, gap) = holder_at(last)?;
        lines.push(String::new());
        let opened = (last < until).then(|| self.opened_without(last + 1, holder)).flatten();
        let place = |slice: usize| self.beat_place(slices[slice].start);
        let (first, ending) = match opened {
            Some(opened) => (self.search.analysis.layers.key.get(opened).previous, Ending::Opens(opened)),
            None => (first, Ending::Open),
        };
        let (table, total) = self.segment_lines((first, holder), ending);
        lines.push(match ending {
            Ending::Open => {
                format!(
                    "After {}, segment by segment from where they part ({gap:.2} apart in all):",
                    place(last)
                )
            }
            Ending::Opens(_) => format!(
                "At {}, a new chord opens after the first's interpretation alone. The two lead-ins into it, \
                 segment by segment from where they part, with the close rules of each one's last chord \
                 ({total:.2} apart in all):",
                place(last + 1)
            ),
        });
        lines.extend(table);
        Some(lines)
    }

    /// Each rule's share of the gap between two hypotheses, over the segments they do not share.
    fn shares(&self, first: KeyHypothesisId, holder: KeyHypothesisId) -> Shares {
        let (differences, _) = crate::engine::trace_difference::trace_difference(
            &self.search.analysis,
            &self.search.slices,
            &self.search.rules,
            (first, holder),
        );
        differences.into_iter().map(|d| (d.rule, d.amount)).collect()
    }

    /// One line per segment start from where the two hypotheses part: the readings that begin there, each
    /// segment's share of the gap by rule, and the gap so far, which it also returns. With `Ending::Opens`,
    /// the last segments of both are closed and a last line gives the move from each into the new segment.
    fn segment_lines(
        &self,
        (first, holder): (KeyHypothesisId, KeyHypothesisId),
        ending: Ending,
    ) -> (Vec<String>, f32) {
        let (analysis, slices, rules) = (&self.search.analysis, &self.search.slices, &self.search.rules);
        let paths = [segments_of(analysis, slices, first), segments_of(analysis, slices, holder)];
        let shared = paths[0].iter().zip(&paths[1]).take_while(|(a, b)| a.hypothesis == b.hypothesis).count();
        let mut rows: BTreeMap<u64, ([String; 2], Shares)> = BTreeMap::new();
        for ((side, path), sign) in paths.iter().enumerate().zip([1.0, -1.0]) {
            for segment in path.iter().skip(shared) {
                let is_open =
                    ending == Ending::Open && path.last().is_some_and(|l| l.hypothesis == segment.hypothesis);
                let row = rows.entry(segment.start.to_bits()).or_default();
                row.0[side] = format!("{}: {}", segment.label.key.name(), segment.label.figure());
                for c in trace_segment(analysis, slices, rules, segment) {
                    if !(is_open && c.hook.ends_with("_close")) {
                        *row.1.entry(c.rule).or_default() += sign * c.weighted;
                    }
                }
            }
        }
        if let Ending::Opens(opened) = ending {
            let segment = segments_of(analysis, slices, opened).pop().expect("a hypothesis has a segment");
            let row = rows.entry(segment.start.to_bits()).or_default();
            row.0 = [
                format!("{}: {}", segment.label.key.name(), segment.label.figure()),
                "(chord goes on)".into(),
            ];
            for (after, sign) in [(first, 1.0), (holder, -1.0)] {
                for c in trace_opening(&analysis.layers, (slices, segment.slices), rules, (after, opened)) {
                    *row.1.entry(c.rule).or_default() += sign * c.weighted;
                }
            }
        }
        let mut total = 0.0;
        let mut lines =
            vec![format!("  {:<10} {:<22} {:<22} {:>8}  rules", "start", "first", "holder", "gap so far")];
        for (start, ([in_first, in_holder], shares)) in rows {
            total += shares.values().sum::<f32>();
            lines.push(format!(
                "  {:<10} {:<22} {:<22} {:>8.2}  {}",
                self.beat_place(f64::from_bits(start)),
                in_first,
                in_holder,
                total,
                strongest(&shares)
            ));
        }
        (lines, total)
    }

    fn beat_place(&self, time: f64) -> String {
        place_of(&self.score.measures, (time / FRAME).round() as usize).unwrap_or_else(|| format!("{time}"))
    }
}

/// The rules whose shares changed most between two moments, as `rule +0.12`.
fn changed_rules(before: &Shares, after: &Shares) -> String {
    let rules: std::collections::BTreeSet<&'static str> =
        before.keys().chain(after.keys()).copied().collect();
    let share = |shares: &Shares, rule: &str| shares.get(rule).copied().unwrap_or(0.0);
    let mut changes: Vec<(&'static str, f32)> =
        rules.into_iter().map(|rule| (rule, share(after, rule) - share(before, rule))).collect();
    changes.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    shares_text(changes.into_iter())
}

/// The rules with the largest shares, as `rule +0.12`.
fn strongest(shares: &Shares) -> String {
    let mut sorted: Vec<(&str, f32)> = shares.iter().map(|(rule, share)| (*rule, *share)).collect();
    sorted.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    shares_text(sorted.into_iter())
}

fn shares_text(shares: impl Iterator<Item = (&'static str, f32)>) -> String {
    let shown: Vec<String> = shares
        .filter(|(_, share)| share.abs() >= SHOWN_CHANGE)
        .take(NAMED_RULES)
        .map(|(rule, share)| format!("{rule} {share:+.2}"))
        .collect();
    shown.join(", ")
}
