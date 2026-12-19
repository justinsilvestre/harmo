//! How often the key held at the moment is open between rival keys, and how often it is right
//! when open and when settled (see `key_status`).
//!
//! Only frames that the main analyst labels and that have a key held at the moment count.

use crate::key_status::analysts::{AnalystKeyStatus, analyst_key_status};
use crate::runner::BenchPiece;
use crate::stability::count_changes;
use harmo::offers::key_status::KeyStatus;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};

/// The margins under which run files record the share of open frames; every entry holds the same count.
pub const KEY_STATUS_MARGINS: [f32; 3] = [0.5, 1.0, 2.0];

/// Some frames, and how many of them have a property.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct FrameTally {
    pub frames: u64,
    pub with: u64,
}

impl FrameTally {
    pub fn add(&mut self, has_property: bool) {
        self.frames += 1;
        self.with += has_property as u64;
    }

    pub fn merge(&mut self, other: &FrameTally) {
        self.frames += other.frames;
        self.with += other.with;
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct KeyStatusCounts {
    pub frames: u64,
    /// The frames open, once for each of `KEY_STATUS_MARGINS`.
    pub open_by_margin: [u64; KEY_STATUS_MARGINS.len()],
    /// The frames open, with those whose key held is the analyst's.
    pub open_right: FrameTally,
    /// The frames settled, with those whose key held is the analyst's.
    pub settled_right: FrameTally,
    /// Where the open frames fall against two analysts' keys, on a piece with two analyses.
    #[serde(default)]
    pub analysts: Option<AnalystKeyStatus>,
}

impl KeyStatusCounts {
    pub fn merge(&mut self, other: &KeyStatusCounts) {
        self.frames += other.frames;
        (0..KEY_STATUS_MARGINS.len()).for_each(|m| self.open_by_margin[m] += other.open_by_margin[m]);
        self.open_right.merge(&other.open_right);
        self.settled_right.merge(&other.settled_right);
        if let Some(theirs) = &other.analysts {
            self.analysts.get_or_insert_with(AnalystKeyStatus::default).merge(theirs);
        }
    }
}

/// Counts the open and settled frames of one piece; `now` holds the readings held at the moment.
pub fn piece_key_status(
    piece: &BenchPiece,
    now: &[Option<Label>],
    statuses: &[Option<KeyStatus>],
) -> KeyStatusCounts {
    let analysts = (piece.analyses.len() >= 2).then(|| analyst_key_status(piece, statuses));
    KeyStatusCounts { analysts, ..key_status_counts(&piece.analyses[0].1, now, statuses) }
}

/// Counts the open and settled frames among those that `expert` labels.
fn key_status_counts(
    expert: &[Option<Label>],
    now: &[Option<Label>],
    statuses: &[Option<KeyStatus>],
) -> KeyStatusCounts {
    let mut counts = KeyStatusCounts::default();
    for (frame, expert) in expert.iter().enumerate() {
        let (Some(expert), Some(held), Some(status)) = (expert, now[frame], statuses[frame]) else {
            continue;
        };
        counts.frames += 1;
        counts.open_by_margin.iter_mut().for_each(|open| *open += status.is_open() as u64);
        let tally = if status.is_open() { &mut counts.open_right } else { &mut counts.settled_right };
        tally.add(held.key == expert.key);
    }
    counts
}

/// Counts the changes of the key held at the moment over the settled frames that `expert` labels,
/// passing over open frames: C, then C or G open, then G counts one change.
pub fn settled_key_changes(
    expert: &[Option<Label>],
    now: &[Option<Label>],
    statuses: &[Option<KeyStatus>],
) -> u64 {
    let is_settled = |frame: usize| statuses[frame].is_some_and(|s| !s.is_open());
    let settled = (0..expert.len()).filter(|&f| expert[f].is_some() && is_settled(f));
    let keys: Vec<_> = settled.filter_map(|f| now[f].map(|l| l.key)).collect();
    count_changes(keys.into_iter().map(Some))
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::engine::model::KeyHypothesisId;
    use harmo::offers::key_status::KeyRival;
    use harmo::pitch::tpc_from_name;
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::Key;

    fn label(key: &str) -> Option<Label> {
        let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
        Some(Label::new(Key::parse(key, "major").unwrap(), None, chord, chord.root))
    }

    fn status(open: bool) -> Option<KeyStatus> {
        let rival =
            open.then(|| KeyRival { hypothesis: KeyHypothesisId::new(1), reading: label("G").unwrap() });
        Some(KeyStatus { leader: KeyHypothesisId::new(0), rival })
    }

    /// Counts the settled changes of the keys held, each frame open when its name ends in `?`.
    fn settled_changes(frames: &[&str]) -> u64 {
        let now: Vec<_> = frames.iter().map(|f| label(f.trim_end_matches('?'))).collect();
        let statuses: Vec<_> = frames.iter().map(|f| status(f.ends_with('?'))).collect();
        settled_key_changes(&vec![label("C"); frames.len()], &now, &statuses)
    }

    #[test]
    fn a_change_across_an_open_frame_counts_once() {
        assert_eq!(settled_changes(&["C", "G?", "G"]), 1);
    }

    #[test]
    fn a_return_to_the_settled_key_after_an_open_frame_is_no_change() {
        assert_eq!(settled_changes(&["C", "G?", "C"]), 0);
    }

    #[test]
    fn frames_the_expert_leaves_unlabeled_do_not_count() {
        let now = [label("C"), label("G"), label("C")];
        let statuses = [status(false); 3];
        assert_eq!(settled_key_changes(&[label("C"), None, label("C")], &now, &statuses), 0);
    }

    #[test]
    fn an_open_frame_counts_under_every_margin() {
        let counts = key_status_counts(&[label("C")], &[label("C")], &[status(true)]);
        assert_eq!(counts.open_by_margin, [1, 1, 1]);
    }

    #[test]
    fn an_open_frame_whose_key_held_is_the_analysts_is_right() {
        let counts = key_status_counts(&[label("C")], &[label("C")], &[status(true)]);
        assert_eq!(counts.open_right, FrameTally { frames: 1, with: 1 });
    }

    #[test]
    fn a_settled_frame_whose_key_held_is_another_is_wrong() {
        let counts = key_status_counts(&[label("C")], &[label("G")], &[status(false)]);
        assert_eq!(counts.settled_right, FrameTally { frames: 1, with: 0 });
    }

    #[test]
    fn merging_adds_the_open_frames_at_each_margin() {
        let mut counts = KeyStatusCounts { open_by_margin: [1, 2, 3], ..KeyStatusCounts::default() };
        counts.merge(&KeyStatusCounts { open_by_margin: [1, 1, 1], ..KeyStatusCounts::default() });
        assert_eq!(counts.open_by_margin, [2, 3, 4]);
    }

    #[test]
    fn merging_keeps_the_analysts_of_either_side() {
        let mut counts = KeyStatusCounts::default();
        counts.merge(&KeyStatusCounts { analysts: Some(AnalystKeyStatus::default()), ..counts });
        assert!(counts.analysts.is_some());
    }

    #[test]
    fn a_tally_counts_the_frames_with_the_property() {
        let mut tally = FrameTally::default();
        [true, false, true].into_iter().for_each(|has| tally.add(has));
        assert_eq!(tally, FrameTally { frames: 3, with: 2 });
    }
}
