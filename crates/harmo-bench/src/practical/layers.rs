//! The practical verdict on one layer of a label: its chord alone, judged as `practical::key`
//! judges its key alone.

use crate::differences::key::split::is_identical_chord;
use crate::practical::chord::{ChordPlace, ChordVerdict, chord_verdict};
use crate::practical::{Category, ExpertRuns, Nature, ReadingRuns};

/// Returns the category of the chord alone of the reading's label at the place, or `None` where the expert
/// gives no label: right where it is the expert's chord, whatever the key, and written differently where it is the
/// expert's chord spelled another way; otherwise the better of the category that a relation on the whole label
/// gives and that of the chord's relation in `practical::chord`, whatever the key; unexplained where the reading
/// gives no label.
pub fn chord_category(expert: &ExpertRuns, judged: &ReadingRuns, place: &ChordPlace) -> Option<Category> {
    let frame = place.frame;
    let truth = expert.view.labels.get(frame).copied().flatten()?;
    let Some(label) = judged.reading.label_at(frame) else {
        return Some(Category::Unexplained);
    };
    if is_identical_chord(&label, &truth) {
        return Some(Category::Right);
    }
    let credited = expert.view.credit_in(judged.reading, frame).map(|credit| credit.nature().category());
    let spans = [judged.reading.span_at(frame), expert.runs.span_at(frame)];
    let related = match chord_verdict(&truth, &label, place, spans) {
        ChordVerdict::Same => Category::Right,
        ChordVerdict::Respelled => Category::Rewritten,
        verdict => verdict.nature().map_or(Category::Unexplained, Nature::category),
    };
    Some(credited.map_or(related, |c| c.min(related)))
}
