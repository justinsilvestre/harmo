//! Facts a listener's memory would hold, measured on pairs of interpretations so far (step 1 of the
//! listener-memory design, docs/design/listener-memory.md).
//!
//! Each fact compares two interpretations so far that read the same moment differently, one ranked above
//! the other, and says which of the two readings it favours, if either. Following the design's principle,
//! most facts are taken from what the two interpretations heard in common before they parted (their shared
//! segments), or from what each has left unresolved. `cadence.own` instead rewards an interpretation for a
//! cadence it heard after parting; it is kept as a control, since rounds 10 to 12 found that rewards of
//! this kind made the engine less accurate.
//!
//! Every fact uses only the segments of the two interpretations as heard, so nothing is taken from music
//! not yet heard.

use harmo::engine::path::SegmentReading;
use harmo::score::slicing::Slice;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use serde::Serialize;
use std::collections::BTreeMap;

/// How many of the shared segments, counted back from the parting, give the pace of chord changes.
const PACE_SEGMENTS: usize = 8;
/// The fewest shared segments from which a pace is taken.
const PACE_MIN_SEGMENTS: usize = 3;
/// How much closer to the pace, in octaves of duration (log base 2), one reading's chord changes must
/// fall than the other's for the pace to favour it.
const PACE_MARGIN: f64 = 0.5;
/// How recently, in quarter notes before the moment, a cadence counts as just heard.
const RECENT_CADENCE: f64 = 8.0;
/// How far into a phrase, in quarter notes, a moment counts as its start.
const PHRASE_START: f64 = 4.0;

/// Which reading of a pair a fact favours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The reading ranked above.
    Above,
    /// The reading ranked below.
    Below,
}

/// The facts that favour one reading of a pair, by name.
pub type Facts = BTreeMap<&'static str, Side>;

/// The segments of two interpretations so far, the one ranked above first, as heard at the same time.
pub type Pair<'a> = [&'a [SegmentReading]; 2];

/// Returns the facts that favour one of two interpretations' readings of slice `at`.
/// `slices` are the slices heard.
pub fn pair_facts(slices: &[Slice], paths: Pair, at: usize) -> Facts {
    let shared = paths[0].iter().zip(paths[1]).take_while(|(a, b)| a.hypothesis == b.hypothesis).count();
    let covering = |path: &[SegmentReading]| path.iter().position(|s| s.slices.0 <= at && at < s.slices.1);
    let (Some(above), Some(below)) = (covering(paths[0]), covering(paths[1])) else { return Facts::new() };
    if above < shared || below < shared {
        return Facts::new();
    }
    let sides = [
        TextureAnalysis { path: paths[0], reading: above },
        TextureAnalysis { path: paths[1], reading: below },
    ];
    let past = &paths[0][..shared];
    let moment = slices[at].start;
    let mut facts = Facts::new();
    let mut add = |name, values: [bool; 2]| {
        if let Some(side) = favoured(values) {
            facts.insert(name, side);
        }
    };
    if let Some(held) = past.last().map(|s| s.label.key) {
        let in_held = sides.map(|side| side.label().key == held);
        add("key.held", in_held);
        let name = if is_confirmed(past, held) { "key.held_confirmed" } else { "key.held_unconfirmed" };
        add(name, in_held);
    }
    if let Some(item) = past.last() {
        add("goal.shared", sides.map(|side| side.is_goal_of(item, shared)));
    }
    let before = sides.map(|side| side.own_item_before(shared));
    add("goal.own_before", before.map(|resolved| resolved == Some(true)));
    add("open.own_before", before.map(|resolved| resolved != Some(false)));
    let since = sides.map(|side| side.item_since());
    add("goal.reading_since", since.map(|resolved| resolved == Some(true)));
    add("open.reading_since", since.map(|resolved| resolved != Some(false)));
    if let Some(pace) = pace(past) {
        let deviations = sides.map(|side| side.pace_deviation(pace, shared));
        add(
            "pace",
            [deviations[0] + PACE_MARGIN < deviations[1], deviations[1] + PACE_MARGIN < deviations[0]],
        );
    }
    if let Some(tonic) = phrase_closing_tonic(slices, past, at) {
        add("phrase.key", sides.map(|side| side.label().key == tonic));
        add("phrase.tonic", sides.map(|side| side.label().key == tonic && is_tonic(side.label())));
    }
    if let Some(key) = recent_cadence(past, moment) {
        add("cadence.shared", sides.map(|side| side.label().key == key));
    }
    add("cadence.own", sides.map(|side| side.has_own_cadence(shared, moment)));
    facts
}

/// Returns the side whose value alone is true.
fn favoured([above, below]: [bool; 2]) -> Option<Side> {
    match (above, below) {
        (true, false) => Some(Side::Above),
        (false, true) => Some(Side::Below),
        _ => None,
    }
}

/// One interpretation so far and the index of its segment that covers the moment.
#[derive(Clone, Copy)]
struct TextureAnalysis<'a> {
    path: &'a [SegmentReading],
    reading: usize,
}

impl TextureAnalysis<'_> {
    fn label(&self) -> &Label {
        &self.path[self.reading].label
    }

    /// Returns whether the item opened by `item`, the last shared segment, is still open at this reading
    /// and this reading's chord is its goal. An item stays open while its own chord sounds on.
    fn is_goal_of(&self, item: &SegmentReading, shared: usize) -> bool {
        let Some(goal) = goal_of(&item.label) else { return false };
        let between = &self.path[shared..self.reading];
        between.iter().all(|s| s.label.root == item.label.root) && self.label().root == goal
    }

    /// Whether this reading's chord is the goal of an item opened by the interpretation's own segment
    /// just before it, after parting: `None` when that segment opens no item or is shared.
    fn own_item_before(&self, shared: usize) -> Option<bool> {
        let before = self.reading.checked_sub(1).filter(|&index| index >= shared)?;
        goal_of(&self.path[before].label).map(|goal| self.label().root == goal)
    }

    /// Whether the item opened by this reading, if it opens one, was completed by the chord heard
    /// since: `None` when it opens no item or no other chord has been heard since.
    fn item_since(&self) -> Option<bool> {
        let goal = goal_of(self.label())?;
        let next = self.path.get(self.reading + 1)?;
        Some(next.label.root == goal)
    }

    /// The mean distance, in octaves of duration, of this reading's chord and the chord before it (where
    /// heard after parting) from the pace heard in common. A chord still sounding counts only once it
    /// has lasted longer than the pace.
    fn pace_deviation(&self, pace: f64, shared: usize) -> f64 {
        let first = self.reading.saturating_sub(1).max(shared);
        let is_open = |index: usize| index + 1 == self.path.len();
        let deviations: Vec<f64> = (first..=self.reading)
            .map(|index| {
                let ratio = ((self.path[index].end - self.path[index].start) / pace).log2();
                if is_open(index) { ratio.max(0.0) } else { ratio.abs() }
            })
            .collect();
        deviations.iter().sum::<f64>() / deviations.len() as f64
    }

    /// Returns whether the interpretation heard, after parting and within the recent past of the moment,
    /// a cadence in the key of this reading.
    fn has_own_cadence(&self, shared: usize, moment: f64) -> bool {
        let key = self.label().key;
        let from = shared.max(1);
        (from..=self.reading).any(|index| {
            let (prev, next) = (&self.path[index - 1], &self.path[index]);
            is_cadence(&prev.label, &next.label)
                && next.label.key == key
                && moment - next.start <= RECENT_CADENCE
        })
    }
}

/// Returns the root of the chord that a dominant or applied dominant waits for: the tonic of the key it
/// is the dominant of. Other chords wait for nothing.
pub fn goal_of(label: &Label) -> Option<harmo::pitch::Tpc> {
    is_dominant(label).then(|| label.reference_key().tonic)
}

/// Returns whether a label reads a dominant chord: a major V or a diminished vii, with or without a
/// seventh, in its own key or applied to another.
fn is_dominant(label: &Label) -> bool {
    let triad = label.quality.triad().unwrap_or(label.quality);
    match label.degree.number {
        5 => triad == Quality::Major,
        7 => triad == Quality::Diminished,
        _ => false,
    }
}

/// Returns whether a label reads the tonic triad of its key, in any inversion.
fn is_tonic(label: &Label) -> bool {
    label.tonicized.is_none() && label.degree.number == 1 && label.degree.alteration == 0
}

/// Returns whether two labels in turn make an authentic cadence: a dominant of the key, then its tonic in
/// root position.
pub fn is_cadence(dominant: &Label, tonic: &Label) -> bool {
    let is_own_dominant = dominant.tonicized.is_none() && is_dominant(dominant);
    is_own_dominant && dominant.key == tonic.key && is_tonic(tonic) && tonic.inversion == 0
}

/// Returns whether a cadence in `key` was heard since the key began, at the end of the shared segments.
fn is_confirmed(past: &[SegmentReading], key: Key) -> bool {
    let start = past.iter().rposition(|s| s.label.key != key).map_or(0, |index| index + 1);
    past[start..].windows(2).any(|pair| is_cadence(&pair[0].label, &pair[1].label))
}

/// Returns the key of the last cadence among the shared segments, if its tonic arrived within the recent
/// past of the moment.
fn recent_cadence(past: &[SegmentReading], moment: f64) -> Option<Key> {
    let pair = past.windows(2).rev().find(|pair| is_cadence(&pair[0].label, &pair[1].label))?;
    (moment - pair[1].start <= RECENT_CADENCE).then_some(pair[1].label.key)
}

/// Returns the pace of chord changes heard in common: the geometric mean duration of the last shared
/// segments, or `None` if too few are shared.
fn pace(past: &[SegmentReading]) -> Option<f64> {
    let recent = &past[past.len().saturating_sub(PACE_SEGMENTS)..];
    if recent.len() < PACE_MIN_SEGMENTS {
        return None;
    }
    let total: f64 = recent.iter().map(|s| (s.end - s.start).max(1e-6).ln()).sum();
    Some((total / recent.len() as f64).exp())
}

/// Returns the key whose tonic closed the phrase before the moment, where the moment falls at the start
/// of a phrase, the phrase before ended on a tonic, and that ending lies in the shared segments.
/// Phrase endings are known only from printed fermatas.
fn phrase_closing_tonic(slices: &[Slice], past: &[SegmentReading], at: usize) -> Option<Key> {
    let phrase = slices[at].phrase;
    let start = slices[..=at].iter().rposition(|s| s.phrase != phrase)? + 1;
    if slices[at].start - slices[start].start >= PHRASE_START {
        return None;
    }
    let closing = past.iter().find(|s| s.slices.0 < start && start <= s.slices.1)?;
    is_tonic(&closing.label).then_some(closing.label.key)
}
