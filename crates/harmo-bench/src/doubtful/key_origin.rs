//! Since when the histories behind a reading have held its key, how it came in, and where the experts heard it.

use super::Told;
use super::chord_origin::AcceptableChords;
use crate::runner::BenchPiece;
use harmo::considered::let_in;
use harmo::engine::model::KeyHypothesisId;
use harmo::heard::Heard;
use harmo::offers::offered::by_states::Given;
use harmo::pitch::Tpc;
use harmo::score::frames::FRAME;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use serde::Serialize;
use std::collections::HashMap;

/// What a key is to a listener who holds one history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// An opening reading that no sign has settled.
    Opening,
    /// The key established.
    Held,
    /// A local tonic beside the key established.
    Local,
    /// Out of play, though the history names its chord in it.
    Named,
    OutOfPlay,
}

/// How a reading's key came to be held, in the history that has held it longest. Keys on one tonic count as one, as keys in play
/// do. Times are in quarter notes back from the moment.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KeyOrigin {
    pub role: Role,
    /// How long it has been in play.
    pub since: f64,
    /// The rule that let in the reading that brought it into play.
    pub by: &'static str,
    /// Whether the chord of that reading was acceptable there.
    pub entered_on_acceptable_chord: bool,
    /// When an expert last heard it, at any time before.
    pub experts_left: Option<f64>,
    /// What the expert's own key is in the same history.
    pub experts_key: Role,
    /// Whether some interpretation holds a reading in it that is offered within the two bars after the moment.
    pub offered_soon: bool,
}

impl KeyOrigin {
    /// Whether an expert has heard the key since it came into play.
    pub fn was_experts(&self) -> bool {
        self.experts_left.is_some_and(|left| left <= self.since)
    }
}

#[derive(Clone, Copy)]
struct Entry {
    slice: usize,
    at: KeyHypothesisId,
    by: &'static str,
}

/// Where each hypothesis began to hold each tonic, found once.
#[derive(Default)]
pub struct KeyOrigins {
    entries: HashMap<(KeyHypothesisId, Tpc), Entry>,
}

impl KeyOrigins {
    pub fn of(
        &mut self,
        heard: &Heard,
        (piece, frame, acceptable): (&BenchPiece, usize, &AcceptableChords),
        (label, given): (&Label, &Given),
    ) -> KeyOrigin {
        let tonic = label.key.tonic;
        let entries = given.givers().into_iter().map(|giver| (giver, self.entry(heard, giver, tonic)));
        let (giver, entry) =
            entries.min_by_key(|(_, entry)| entry.slice).expect("a reading is offered from a hypothesis");
        let experts = |frame: usize| {
            piece.analyses.iter().filter_map(move |(_, labels)| labels.get(frame).copied().flatten())
        };
        let left = (0..=frame).rev().find(|&f| experts(f).any(|expert| expert.key.tonic == tonic));
        let began = heard.slices()[entry.slice].start;
        let entered = (began / FRAME).ceil() as usize;
        let chord = heard.segment(entry.at).heard.chord;
        KeyOrigin {
            role: role(heard, giver, tonic),
            since: heard.slices()[heard.now()].start - began,
            by: entry.by,
            entered_on_acceptable_chord: acceptable.has(&chord, entered)
                || experts(entered).any(|expert| expert.chord() == chord),
            experts_left: left.map(|left| (frame - left) as f64 * FRAME),
            experts_key: experts(frame)
                .next()
                .map_or(Role::OutOfPlay, |expert| role(heard, giver, expert.key.tonic)),
            offered_soon: false,
        }
    }

    /// Where the history of a hypothesis began to hold the tonic in play, without a break since.
    fn entry(&mut self, heard: &Heard, from: KeyHypothesisId, tonic: Tpc) -> Entry {
        let mut passed = Vec::new();
        let mut at = from;
        let found = loop {
            if let Some(&known) = self.entries.get(&(at, tonic)) {
                break known;
            }
            passed.push(at);
            let before = heard.parent_of(at);
            if before == KeyHypothesisId::NONE || role(heard, before, tonic) == Role::OutOfPlay {
                break Entry { slice: heard.slice_of(at), at, by: let_in(heard, at).rule() };
            }
            at = before;
        };
        self.entries.extend(passed.into_iter().map(|hypothesis| ((hypothesis, tonic), found)));
        found
    }
}

fn role(heard: &Heard, hypothesis: KeyHypothesisId, tonic: Tpc) -> Role {
    let is_named = heard.segment(hypothesis).function.key.tonic == tonic;
    let play = heard.keys_in_play(hypothesis).map(|keys| keys.play);
    let is_established = play.is_some_and(|play| play.established.tonic == tonic);
    match play {
        Some(play) if play.opening && (is_established || is_named) => Role::Opening,
        Some(_) if is_established => Role::Held,
        Some(play) if play.locals.has_tonic(tonic) => Role::Local,
        _ if is_named => Role::Named,
        _ => Role::OutOfPlay,
    }
}

/// How many frames after a moment `KeyOrigin::offered_soon` looks: the eight quarter notes within which a common chord is named
/// in the key to come (`harmo::offers::offer::common_chord::PIVOT_WINDOW`).
const SOON: usize = (harmo::offers::offer::common_chord::PIVOT_WINDOW / FRAME) as usize;

/// Finds which readings are in a key that is held by an interpretation and offered soon after, given all those of a piece in time
/// order.
pub fn tell_keys_offered(told: &mut [Told]) {
    let mut next: HashMap<Key, usize> = HashMap::new();
    let mut last = told.len();
    while last > 0 {
        let frame = told[last - 1].frame;
        let first = told[..last].partition_point(|told| told.frame < frame);
        for reading in &mut told[first..last] {
            let offered = next.get(&reading.reading.key);
            reading.key.offered_soon = offered.is_some_and(|&offered| offered < frame + SOON);
        }
        let held = told[first..last].iter().filter(|told| told.rules.offered == "held");
        next.extend(held.map(|told| (told.reading.key, frame)));
        last = first;
    }
}
