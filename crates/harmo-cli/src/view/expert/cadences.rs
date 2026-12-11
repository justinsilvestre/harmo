//! A piece's labeled cadences or phrase endings, each judged by the cadences and phrase endings that the readings
//! offered near it hear, as the bench judges them.

use crate::view::expert::EngineReading;
use harmo::heard::Heard;
use harmo::offers::offered::closure::{OfferedHearing, hear_offered};
use harmo_bench::cadence::labels::{CadenceLabel, CadenceSource};
use harmo_bench::cadence::matching::CADENCE_TOLERANCE;
use harmo_bench::runner::BenchPiece;
use serde::Serialize;

/// The labeled cadences or phrase endings of a piece.
#[derive(Serialize)]
pub struct ExpertCadences {
    /// True when the labels are phrase endings, which name no cadence type.
    pub are_phrase_endings: bool,
    pub labels: Vec<ExpertCadence>,
}

/// A labeled cadence or phrase ending.
#[derive(Serialize, PartialEq, Debug)]
pub struct ExpertCadence {
    /// When the chord it arrives on begins, in quarter notes from the start of the piece.
    pub time: f64,
    /// The cadence's type as DCML abbreviates it, or `None` for a phrase ending.
    pub kind: Option<&'static str>,
    pub key: Option<String>,
    /// Whether a reading offered at a moment within the bench's tolerance hears a cadence of the label's type there,
    /// or for a phrase ending, ends a phrase there.
    pub is_found: bool,
    /// For a labeled cadence, the type that the engine offers near it: the label's own where it is found, and
    /// otherwise the type heard by the highest-ranked reading at the moment nearest the label that has a cadence.
    pub engine_kind: Option<&'static str>,
    /// Whether that cadence, or for a phrase ending that ending, is heard by the reading ranked first at its moment.
    pub is_ranked_first: bool,
}

/// What the readings offered at one moment hear there, in the order offered.
struct MomentHeard {
    time: f64,
    /// The types of the cadences each reading hears arriving at the moment.
    kinds: Vec<Vec<&'static str>>,
    /// Whether each reading ends a phrase at the moment.
    endings: Vec<bool>,
}

/// Returns the piece's labels judged by what the readings offered two bars after each moment hear there,
/// or `None` when it has no labels.
pub fn expert_cadences(piece: &BenchPiece, engine: &EngineReading) -> Option<ExpertCadences> {
    let labels = piece.cadence_labels.as_ref()?;
    let settled = Heard::moments(engine.analysis, &piece.slices, engine.config.offers.settled_lag);
    let hearings = hear_offered(
        settled.map(|heard| heard.with_score(&piece.melody, &piece.measures)),
        &engine.config.offers,
    );
    let moments: Vec<MomentHeard> =
        hearings.iter().enumerate().map(|(at, heard)| moment_heard(piece.slices[at].start, heard)).collect();
    let judged = |label: &CadenceLabel| judged(label, &moments);
    Some(ExpertCadences {
        are_phrase_endings: labels.source == CadenceSource::PhraseEnds,
        labels: labels.labels.iter().map(judged).collect(),
    })
}

fn moment_heard(time: f64, heard: &[OfferedHearing]) -> MomentHeard {
    MomentHeard {
        time,
        kinds: heard.iter().map(|h| h.cadences_now().map(|c| c.kind.abbreviation()).collect()).collect(),
        endings: heard.iter().map(|h| h.ends_phrase).collect(),
    }
}

/// Judges one label by the moments within the tolerance of it.
fn judged(label: &CadenceLabel, moments: &[MomentHeard]) -> ExpertCadence {
    let near: Vec<&MomentHeard> =
        moments.iter().filter(|m| (m.time - label.time).abs() <= CADENCE_TOLERANCE + 1e-6).collect();
    let kind = label.kind.map(|kind| kind.abbreviation());
    let (is_found, engine_kind, is_ranked_first) = match kind {
        Some(kind) => offered_cadence(kind, label.time, &near),
        None => (
            near.iter().any(|m| m.endings.contains(&true)),
            None,
            near.iter().any(|m| m.endings.first() == Some(&true)),
        ),
    };
    ExpertCadence {
        time: label.time,
        kind,
        key: label.key.map(|key| key.name()),
        is_found,
        engine_kind,
        is_ranked_first,
    }
}

/// Returns whether a cadence of the labeled type is offered near the label, the type offered there, and whether
/// the reading ranked first at its moment hears it.
fn offered_cadence(
    kind: &'static str,
    time: f64,
    near: &[&MomentHeard],
) -> (bool, Option<&'static str>, bool) {
    let hears = |kinds: &Vec<&'static str>| kinds.contains(&kind);
    if near.iter().any(|m| m.kinds.iter().any(hears)) {
        return (true, Some(kind), near.iter().any(|m| m.kinds.first().is_some_and(hears)));
    }
    let distance = |m: &&&MomentHeard| (m.time - time).abs();
    let heard = near.iter().filter(|m| m.kinds.iter().any(|kinds| !kinds.is_empty()));
    let nearest = heard.min_by(|a, b| distance(a).total_cmp(&distance(b)));
    let first =
        nearest.and_then(|m| m.kinds.iter().enumerate().find_map(|(rank, k)| k.first().map(|&k| (rank, k))));
    (false, first.map(|(_, k)| k), first.is_some_and(|(rank, _)| rank == 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::readers::cadence::CadenceKind;

    fn label(kind: Option<CadenceKind>) -> CadenceLabel {
        CadenceLabel { time: 4.0, kind, key: None }
    }

    fn moment(time: f64, kinds: &[Option<&'static str>], endings: &[bool]) -> MomentHeard {
        let kinds = kinds.iter().map(|kind| kind.iter().copied().collect()).collect();
        MomentHeard { time, kinds, endings: endings.to_vec() }
    }

    #[test]
    fn a_cadence_of_the_labeled_type_offered_after_the_first_is_found() {
        let moments = [moment(4.5, &[Some("IAC"), Some("PAC")], &[false, false])];
        assert!(judged(&label(Some(CadenceKind::Pac)), &moments).is_found);
    }

    #[test]
    fn a_cadence_found_only_after_the_first_reading_is_not_the_first_readings() {
        let moments = [moment(4.5, &[Some("IAC"), Some("PAC")], &[false, false])];
        assert!(!judged(&label(Some(CadenceKind::Pac)), &moments).is_ranked_first);
    }

    #[test]
    fn a_label_not_found_carries_the_type_of_the_highest_ranked_reading_nearest_it() {
        let moments = [
            moment(3.0, &[Some("HC")], &[false]),
            moment(4.5, &[None, Some("IAC"), Some("HC")], &[false; 3]),
        ];
        assert_eq!(judged(&label(Some(CadenceKind::Pac)), &moments).engine_kind, Some("IAC"));
    }

    #[test]
    fn a_label_with_nothing_near_it_is_not_found() {
        let moments = [moment(8.0, &[Some("PAC")], &[true])];
        assert!(!judged(&label(Some(CadenceKind::Pac)), &moments).is_found);
    }

    #[test]
    fn a_phrase_ending_that_an_offered_reading_ends_is_found() {
        let moments = [moment(4.0, &[None, None], &[false, true])];
        assert!(judged(&label(None), &moments).is_found);
    }

    #[test]
    fn a_phrase_ending_of_the_reading_ranked_first_is_its() {
        let moments = [moment(4.0, &[None, None], &[true, false])];
        assert!(judged(&label(None), &moments).is_ranked_first);
    }
}
