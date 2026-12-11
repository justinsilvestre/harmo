//! The trace of a key change: the `modulation.*` rules that found its pivot chord, each with what it found.

use super::rules::{CHANGE_OF_MODE, NO_COMMON_CHORD, PIVOT_CHORD, POINT_OF_MODULATION};
use super::{KeyChange, Passage};
use crate::pitch::tpc_name;
use crate::readers::Finding;
use crate::theory::key::Key;
use crate::theory::label::Label;
use crate::theory::pivot::can_pivot;

/// Returns the Roman numeral of a label's chord in a key, in the label's inversion.
/// In the label's own key it is the numeral the label gives, which may be that of an applied chord,
/// so that it agrees with the reading. In another key it is the numeral of the chord's root there.
pub fn figure_in(label: &Label, key: Key) -> String {
    if label.key == key {
        return label.figure();
    }
    Label::new(key, None, label.chord(), label.bass()).figure()
}

/// Names a label's chord by root and quality, such as "CM".
pub fn chord_name(label: &Label) -> String {
    format!("{}{}", tpc_name(label.root), label.quality.label())
}

/// Returns what each rule found for a key change of a reading, given as its chords in order.
pub fn trace_key_change(change: &KeyChange, chords: &[Label]) -> Vec<Finding> {
    let (from, to) = (change.from.name(), change.to.name());
    if change.passage == Passage::ChangeOfMode {
        let tonic = tpc_name(change.to.tonic);
        return vec![Finding::new(CHANGE_OF_MODE.id, format!("{from} to {to}: the tonic stays {tonic}"))];
    }
    let before = &chords[change.point - 1];
    let passage = match change.passage {
        Passage::Pivot(_) => Finding::new(
            PIVOT_CHORD.id,
            format!(
                "the chord before it, {}, belongs to both keys: {} in {from} and {} in {to}",
                chord_name(before),
                figure_in(before, change.from),
                figure_in(before, change.to)
            ),
        ),
        _ => Finding::new(
            NO_COMMON_CHORD.id,
            format!(
                "the chord before it, {} ({} in {}), does not belong to both keys",
                chord_name(before),
                before.figure(),
                before.key.name()
            ),
        ),
    };
    vec![point_finding(change, &chords[change.point]), passage]
}

fn point_finding(change: &KeyChange, point: &Label) -> Finding {
    let (from, to) = (change.from.name(), change.to.name());
    let named = format!("{} in {to} ({})", point.figure(), chord_name(point));
    let found = if can_pivot(point.chord(), change.from, change.to) {
        format!("every chord read in {to} belongs to both keys, so the first of them, {named}, is taken")
    } else {
        format!("{named} is the first chord read in {to} that does not belong to both {from} and {to}")
    };
    Finding::new(POINT_OF_MODULATION.id, found)
}
