//! The events that the readings offered at a moment hear there: cadences, phrase endings, key changes and
//! tonicizations, each listed once with every offered reading that hears it, and marked open to interpretation
//! where the readings offered there differ on it.

use crate::output::analysis::Status;
use crate::output::offered::moments::{HeardThere, OfferedMoment};
use crate::output::phrases::PlaceOutput;
use serde::Serialize;

/// A reading offered at a moment, as the offer list gives it.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct OfferedHearer {
    /// Its place in the offer list, from 1.
    pub rank: usize,
    pub key: String,
    pub figure: String,
    /// How far its hypothesis falls below the best of the beam, or for a reading recalled from those offered at
    /// the time, below the best of the beam that offered it then.
    pub score_gap: f32,
    /// Whether the reading is recalled from those offered at the time: the chord in the key in which it was heard then,
    /// or its harmony as heard then at another level of detail.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub recalled: bool,
}

/// An event that readings offered at a moment hear there.
#[derive(Serialize, Debug, PartialEq)]
pub struct OfferedEvent<T> {
    #[serde(flatten)]
    pub event: T,
    /// The offered readings that hear it, in offer order.
    pub heard_by: Vec<OfferedHearer>,
    /// The slice after which the offered readings are judged, from which a listener knows of it.
    pub heard: PlaceOutput,
    /// Interpretive where some reading offered at the moment does not hear it, so that the readings offered there
    /// differ on it; Determined where every one does.
    pub status: Status,
    /// Whether the reading ranked first at the end has it too, which only a view of the whole piece may read.
    pub in_top: bool,
}

/// Lists, moment by moment, the events that `events_of` finds in each offered reading, each marked with whether
/// `is_top` finds it in the reading ranked first at the end. An event that several readings hear at one moment,
/// as `is_same` tells, is listed once, as the first of them has it.
pub fn offered_events<T: Clone>(
    moments: &[OfferedMoment],
    events_of: impl Fn(&OfferedMoment, &HeardThere) -> Vec<T>,
    is_top: impl Fn(&T) -> bool,
    is_same: impl Fn(&T, &T) -> bool,
) -> Vec<OfferedEvent<T>> {
    let mut listed: Vec<OfferedEvent<T>> = Vec::new();
    for moment in moments {
        let first = listed.len();
        for reading in &moment.readings {
            for event in events_of(moment, reading) {
                match listed[first..].iter_mut().find(|other| is_same(&other.event, &event)) {
                    Some(other) => other.heard_by.push(reading.hearer.clone()),
                    None => listed.push(OfferedEvent {
                        in_top: is_top(&event),
                        event,
                        heard_by: vec![reading.hearer.clone()],
                        heard: moment.heard.clone(),
                        status: Status::Determined,
                    }),
                }
            }
        }
        for event in &mut listed[first..] {
            if event.heard_by.len() < moment.readings.len() {
                event.status = Status::Interpretive;
            }
        }
    }
    listed
}
