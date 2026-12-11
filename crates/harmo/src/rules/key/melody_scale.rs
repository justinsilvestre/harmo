//! An example of a rule on trial, compiled only for the tests: whether the melody note of each slice belongs
//! to the scale of the reading's key. It reports findings without principles or wording of its own,
//! and is off at weight 0, so it shows only once registered and given a weight with `--weights`.

use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::KeySliceContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::rule::{Hook, Rule, Topic};

pub const RULES: &[Rule] = &[Rule {
    id: "key.melody_scale",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "A trial: prefer keys whose scale holds the melody. Each slice earns its duration when its \
              melody note belongs to the scale of the reading's key, and loses it when it does not.",
    citations: &[],
    principles: &[],
    explainers: &[Explainer::KeySlice(assess_melody_scale)],
    default_weight: 0.0,
    params: &[],
    hooks: &[Hook::Key(KeyHook::Slice(melody_scale))],
}];

fn melody_scale(context: &KeySliceContext, params: &[f64]) -> f32 {
    assess_melody_scale(context, params, &mut Silent)
}

/// Scores a slice as `melody_scale` does, and records its melody note, as in or outside the key's scale,
/// with its scale degree.
pub fn assess_melody_scale<R: Recorder>(context: &KeySliceContext, _: &[f64], recorder: &mut R) -> f32 {
    let notes = context.slice.notes.iter().enumerate();
    let Some((index, note)) = notes.filter(|(_, n)| n.melody).max_by_key(|(_, n)| n.midi) else { return 0.0 };
    let key = context.reading.function.key;
    let is_in_scale = key.is_scale_tone(note.tpc);
    let duration = context.slice.duration as f32;
    let score = if is_in_scale { duration } else { -duration };
    if R::ON {
        let (role, bears) =
            if is_in_scale { ("in_scale", Bears::For) } else { ("outside_scale", Bears::Against) };
        let finding = Finding::new("melody_note", score)
            .at(context.index)
            .note(context.index, index, role)
            .value("degree", key.degree_of(note.tpc).label())
            .condition(role, bears);
        recorder.record(finding);
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::finding::Finding;
    use crate::engine::path::segments_of;
    use crate::engine::ruleset::RuleSet;
    use crate::engine::search::{Config, analyze};
    use crate::engine::test_layers::i_v_i;
    use crate::engine::trace::{trace_findings, trace_segment};

    /// Returns, for each segment of the reading ranked first at the end of I–V–I with its top notes as the melody,
    /// the trial rule's findings beside its traced evidence there, with the rule switched on by a weight.
    fn traced() -> Vec<(Vec<Finding>, f32)> {
        let mut slices = i_v_i();
        for slice in &mut slices {
            slice.notes.iter_mut().max_by_key(|n| n.midi).unwrap().melody = true;
        }
        let catalog = [crate::rules::default_rules(), RULES.to_vec()].concat();
        let rules = RuleSet::new(catalog, &[("key.melody_scale".to_string(), 1.0)].into()).unwrap();
        let analysis = analyze(&slices, &rules, &Config::default());
        let segments = segments_of(&analysis, &slices, analysis.settled[0].0);
        segments
            .iter()
            .map(|segment| {
                let found =
                    trace_findings(&analysis.layers, (&slices, segment.slices), &rules, segment.hypothesis);
                let mine: Vec<Finding> = found.into_iter().filter(|f| f.rule == "key.melody_scale").collect();
                let contributions = trace_segment(&analysis, &slices, &rules, segment);
                let raw = contributions.iter().filter(|c| c.rule == "key.melody_scale").map(|c| c.raw).sum();
                (mine, raw)
            })
            .collect()
    }

    #[test]
    fn a_trial_rule_reports_a_finding_at_each_slice_once_weighted() {
        assert_eq!(traced().iter().map(|(found, _)| found.len()).sum::<usize>(), 3);
    }

    #[test]
    fn a_trial_rules_findings_sum_to_its_traced_evidence() {
        assert!(
            traced().iter().all(|(found, raw)| (found.iter().map(|f| f.raw).sum::<f32>() - raw).abs() < 1e-6)
        );
    }
}
