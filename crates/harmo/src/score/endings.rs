//! Reads the first and later endings of repeats from a MusicXML part.

use super::model::{LaterEnding, Measure};
use roxmltree::Node;

/// Returns the later endings that the part's measures begin, given the measures' times.
/// An ending numbered 1 (alone or with others, as in "1, 2") is a first ending; any other ending is a
/// later ending of the repeat whose first ending came last before it.
pub fn later_endings(part: Node, measures: &[Measure]) -> Vec<LaterEnding> {
    let mut found = Vec::new();
    let mut first_start = None;
    let starts = part.children().filter(|n| n.has_tag_name("measure")).enumerate();
    for (index, number) in starts.filter_map(|(index, m)| ending_number(m).map(|number| (index, number))) {
        let Some(start) = measures.get(index).map(|m| m.start) else { continue };
        if is_first(&number) {
            first_start = Some(start);
        } else if let Some(first_start) = first_start.filter(|&first| first < start) {
            found.push(LaterEnding { first_start, start });
        }
    }
    found
}

/// Returns the number of the ending that the measure begins, if it begins one.
fn ending_number(measure: Node) -> Option<String> {
    let barlines = measure.children().filter(|n| n.has_tag_name("barline"));
    let endings = barlines.flat_map(|barline| barline.children().filter(|n| n.has_tag_name("ending")));
    let start = endings.into_iter().find(|ending| ending.attribute("type") == Some("start"))?;
    Some(start.attribute("number").unwrap_or("").to_string())
}

fn is_first(number: &str) -> bool {
    number.split([',', ' ', '.']).any(|part| part.trim() == "1")
}
