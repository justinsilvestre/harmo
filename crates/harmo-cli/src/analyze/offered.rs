//! The lines that `analyze` prints after the spans: the cadences, phrase endings, key changes and tonicizations that
//! the readings offered at each moment hear there, as `bench --cadences` judges them, each with the readings that
//! hear it and a `?` where the readings offered there differ on it.

use harmo::output::analysis::{AnalysisOutput, Status};
use harmo::output::cadences::CadencePlaceOutput;
use harmo::output::key::changes::{OfferedKeyChangeOutput, PassageKind};
use harmo::output::offered::events::{OfferedEvent, OfferedHearer};
use harmo::output::phrases::PlaceOutput;
use harmo::output::tonicizations::TonicizationReading;

/// Returns the four sections, each a heading and a line per event, with an empty line between them.
pub fn offered_sections(output: &AnalysisOutput) -> Vec<String> {
    let mut lines = section("cadences offered:", &output.cadences.offered, cadence);
    lines.push(String::new());
    lines.extend(section("phrase endings offered:", &output.phrases.offered, ending));
    lines.push(String::new());
    lines.extend(section("key changes offered:", &output.key_changes.offered, key_change));
    lines.push(String::new());
    lines.extend(section("tonicizations offered:", &output.tonicizations.offered, tonicization));
    lines
}

/// Returns a heading and a line per event: where it is, a `?` when it is open, what it is, and the readings
/// offered that hear it.
fn section<T>(heading: &str, events: &[OfferedEvent<T>], describe: fn(&T) -> Described) -> Vec<String> {
    let mut lines = vec![heading.to_string()];
    lines.extend(events.iter().map(|event| event_line(event, describe(&event.event))));
    lines
}

/// What an event is, and where.
struct Described {
    measure: String,
    time: f64,
    text: String,
}

fn event_line<T>(event: &OfferedEvent<T>, described: Described) -> String {
    let marker = if event.status == Status::Interpretive { "?" } else { " " };
    let hearers: Vec<String> = event.heard_by.iter().map(hearer).collect();
    let place = format!("m{:<5} {:>7.2}", described.measure, described.time);
    format!("{place} {marker} {}; heard by {}", described.text, hearers.join(", "))
}

/// Names a reading offered by its place in the offer list and its Roman numeral in its key.
pub fn hearer(hearer: &OfferedHearer) -> String {
    format!("{}. {} in {}", hearer.rank, hearer.figure, hearer.key)
}

fn cadence(cadence: &CadencePlaceOutput) -> Described {
    let text = format!("{} in {}", cadence.cadence.kind, cadence.cadence.key);
    Described { measure: cadence.measure.clone(), time: cadence.time, text }
}

fn ending(place: &PlaceOutput) -> Described {
    Described { measure: place.measure.clone(), time: place.time, text: "phrase ending".into() }
}

/// Describes a key change at its pivot chord where it has one, with the chord's double label and where the new
/// key begins, and otherwise where the new key begins. Where it may begin at several places, the last is given too.
fn key_change(offered: &OfferedKeyChangeOutput) -> Described {
    let OfferedKeyChangeOutput { change, until } = offered;
    let keys = format!("{} to {}", change.from, change.to);
    let or_later = match until.time > change.time {
        true => format!(", or later, up to m{} {:.2}", until.measure, until.time),
        false => String::new(),
    };
    let Some(pivot) = &change.pivot else {
        let why = match change.passage {
            PassageKind::ChangeOfMode => "change of mode",
            _ => "no pivot chord (no diatonic common chord before the point of modulation)",
        };
        return Described {
            measure: change.measure.clone(),
            time: change.time,
            text: format!("{keys}: {why}{or_later}"),
        };
    };
    let text = format!(
        "{keys}: pivot chord {}; {} from m{} {:.2}{or_later}",
        pivot.label, change.to, change.measure, change.time
    );
    Described { measure: pivot.measure.clone(), time: pivot.time, text }
}

fn tonicization(turn: &TonicizationReading) -> Described {
    let text =
        format!("toward {}, {} of {}; last chord at {:.2}", turn.key, turn.degree, turn.home, turn.last);
    Described { measure: turn.measure.clone(), time: turn.start, text }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::output::cadences::alternatives::CadenceReading;
    use harmo::output::key::changes::{KeyChangeReading, PivotOutput};

    fn hearer_at(rank: usize, figure: &str, key: &str) -> OfferedHearer {
        OfferedHearer { rank, shares_rank: false, key: key.into(), figure: figure.into() }
    }

    fn offered<T>(event: T, status: Status, heard_by: Vec<OfferedHearer>) -> OfferedEvent<T> {
        let heard = PlaceOutput { slice: 9, time: 48.0, measure: "13".into() };
        OfferedEvent { event, heard_by, heard, status, in_top: false }
    }

    fn half_in_g() -> CadencePlaceOutput {
        CadencePlaceOutput {
            cadence: CadenceReading { kind: "HC", key: "G".into() },
            slice: 3,
            time: 44.0,
            measure: "12".into(),
        }
    }

    #[test]
    fn an_open_cadence_is_marked_and_names_the_readings_that_hear_it() {
        let event = offered(half_in_g(), Status::Interpretive, vec![hearer_at(2, "V", "G")]);
        assert_eq!(event_line(&event, cadence(&event.event)), "m12      44.00 ? HC in G; heard by 2. V in G");
    }

    #[test]
    fn a_key_change_through_a_pivot_is_placed_at_the_pivot() {
        let pivot = PivotOutput {
            time: 16.0,
            measure: "5".into(),
            chord: "CM".into(),
            from_figure: "I".into(),
            to_figure: "IV".into(),
            label: "C: I = G: IV".into(),
        };
        let change = KeyChangeReading {
            time: 18.0,
            measure: "5".into(),
            from: "C".into(),
            to: "G".into(),
            passage: PassageKind::Pivot,
            pivot: Some(pivot),
        };
        let until = PlaceOutput { slice: 7, time: 22.0, measure: "6".into() };
        let change = OfferedKeyChangeOutput { change, until };
        let event = offered(change, Status::Interpretive, vec![hearer_at(1, "V", "G")]);
        assert_eq!(
            event_line(&event, key_change(&event.event)),
            "m5       16.00 ? C to G: pivot chord C: I = G: IV; G from m5 18.00, or later, up to m6 22.00; heard by 1. V in G"
        );
    }
}
