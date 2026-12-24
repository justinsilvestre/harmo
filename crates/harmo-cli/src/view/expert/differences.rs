//! Where none of the readings that the engine offers is an analyst's label, judged frame by frame by the bench's
//! practical verdicts.

use crate::view::expert::ExpertReading;
use harmo::score::frames::FRAME;
use harmo::theory::label::Label;
use harmo_bench::equivalence::Credit;
use harmo_bench::practical::tally::PieceExperts;
use harmo_bench::practical::{Category, Kind};
use serde::Serialize;

/// A stretch in which no reading offered is the analyst's label, and in which the analyst's label, the best
/// reading offered and its verdict stay the same. Times are in quarter notes from the start of the piece.
#[derive(Serialize, PartialEq, Debug)]
pub struct Difference {
    pub start: f64,
    pub end: f64,
    /// The verdict on the best reading offered against this analyst: "written differently", "defensible" or
    /// "unexplained".
    pub verdict: &'static str,
    /// Why the reading gets that verdict. For a label written differently, the name of the equivalence, as
    /// `Credit::name` gives it; otherwise the rule that makes it defensible, or what differs in an unexplained label,
    /// as `Kind::id` gives it.
    pub reason: &'static str,
    /// The first of the readings offered with the best verdict, or `None` where no reading is offered.
    pub offered: Option<BestOffered>,
}

/// The reading offered at a moment that comes closest to an analyst's label.
#[derive(Serialize, PartialEq, Debug)]
pub struct BestOffered {
    pub reading: ExpertReading,
    /// Its place in the order of the readings offered, 0 for the reading ranked first.
    pub rank: usize,
}

/// The reading offered at a frame that comes closest to the analyst's label, with its verdict.
#[derive(Clone, Copy, PartialEq)]
struct Offered {
    label: Label,
    rank: usize,
    kind: Kind,
    credit: Option<Credit>,
}

/// How the best reading offered at a frame differs from the analyst's label.
#[derive(Clone, Copy, PartialEq)]
struct FrameDifference {
    expert: Label,
    offered: Option<Offered>,
}

/// Returns the stretches in which no reading offered is the label of the analyst with the given index,
/// each judged by the best verdict among the readings offered there against that analyst alone.
/// `offered` holds the readings offered at each frame, the one ranked first first.
pub fn differences(
    experts: &PieceExperts,
    analyst: (usize, &[Option<Label>]),
    offered: &[Vec<Label>],
) -> Vec<Difference> {
    let (index, labels) = analyst;
    let best = best_offered(experts, index, offered);
    let frame_difference = |frame: usize| {
        let offered = best.get(frame).copied().flatten();
        if offered.is_some_and(|offered| offered.kind.category() == Category::Right) {
            return None;
        }
        Some(FrameDifference { expert: labels[frame]?, offered })
    };
    stretches(&(0..labels.len()).map(frame_difference).collect::<Vec<_>>())
}

/// Returns, at each frame, the first reading offered whose verdict against one analyst is the best there.
/// The readings of one rank are judged together as a reading of the piece, as the bench judges them.
fn best_offered(experts: &PieceExperts, index: usize, offered: &[Vec<Label>]) -> Vec<Option<Offered>> {
    let ranks = offered.iter().map(Vec::len).max().unwrap_or(0);
    let mut best: Vec<Option<Offered>> = vec![None; offered.len()];
    for rank in 0..ranks {
        let labels: Vec<Option<Label>> = offered.iter().map(|at| at.get(rank).copied()).collect();
        let kinds = experts.kinds_against(index, &labels);
        let credits = experts.credits_against(index, &labels);
        for (frame, kind) in kinds.into_iter().enumerate() {
            let (Some(label), Some(kind)) = (labels[frame], kind) else { continue };
            if best[frame].is_none_or(|found| kind.category() < found.kind.category()) {
                best[frame] = Some(Offered { label, rank, kind, credit: credits[frame] });
            }
        }
    }
    best
}

/// Joins neighboring frames that differ in the same way into stretches.
fn stretches(frames: &[Option<FrameDifference>]) -> Vec<Difference> {
    let mut found = Vec::new();
    let mut start = 0;
    for frame in 1..=frames.len() {
        if frame < frames.len() && frames[frame] == frames[start] {
            continue;
        }
        if let Some(difference) = frames[start] {
            found.push(described(difference, (start, frame)));
        }
        start = frame;
    }
    found
}

/// Describes a difference over the frames from `start` up to `end`. Where no reading is offered, the music is
/// unexplained, as unread.
fn described(difference: FrameDifference, (start, end): (usize, usize)) -> Difference {
    let kind = difference.offered.map_or(Kind::Unread, |offered| offered.kind);
    let credit = difference.offered.and_then(|offered| offered.credit);
    Difference {
        start: start as f64 * FRAME,
        end: end as f64 * FRAME,
        verdict: kind.category().name(),
        reason: reason(kind, credit),
        offered: difference
            .offered
            .map(|offered| BestOffered { reading: ExpertReading::of(&offered.label), rank: offered.rank }),
    }
}

/// Names why the reading stands as it does: the relation on the whole label that decides it, or the kind.
fn reason(kind: Kind, credit: Option<Credit>) -> &'static str {
    match credit {
        Some(credit) if kind.is_credited() => credit.name(),
        _ => kind.id(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use harmo::pitch::tpc_from_name;
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::Key;
    use harmo_bench::equivalence::{ExpertEquivalents, FrameSounds};
    use harmo_bench::runner::{BenchPiece, EvalConfig};

    /// A major triad in root position, read as a chord of C major.
    pub fn label(root: &str) -> Label {
        chord("C", root, Quality::Major)
    }

    fn chord(key: &str, root: &str, quality: Quality) -> Label {
        let root = tpc_from_name(root).unwrap();
        Label::new(Key::parse(key, "major").unwrap(), None, Chord::new(root, quality), root)
    }

    /// A piece of silence with one analysis, labelled frame by frame.
    fn piece(expert: &[Label]) -> BenchPiece {
        let labels: Vec<Option<Label>> = expert.iter().copied().map(Some).collect();
        let frames = labels.len();
        let sounds = FrameSounds {
            sounding: vec![0; frames],
            lowest: vec![None; frames],
            lowest_midi: vec![[u8::MAX; 12]; frames],
            rising: vec![0; frames],
        };
        BenchPiece {
            id: "silence".into(),
            sets: vec![],
            slices: vec![],
            measures: vec![],
            equivalents: vec![ExpertEquivalents::new(&labels, &sounds)],
            analyses: vec![("main".into(), labels)],
            sounds,
            cadence_labels: None,
            phrase_ends: None,
            second_phrase_ends: None,
            melody: vec![],
            surface: vec![None; frames],
            thin: vec![false; frames],
        }
    }

    /// Compares the readings offered at each frame with an expert's labels, over silence.
    fn compare(expert: &[Label], offered: &[&[Label]]) -> Vec<Difference> {
        let piece = piece(expert);
        let config = EvalConfig { timing_tolerance: 0.0, ..EvalConfig::default() };
        let experts = PieceExperts::new(&piece, &config);
        let offered: Vec<Vec<Label>> = offered.iter().map(|at| at.to_vec()).collect();
        differences(&experts, (0, &piece.analyses[0].1), &offered)
    }

    #[test]
    fn a_reading_ranked_first_that_matches_the_expert_has_no_differences() {
        assert_eq!(compare(&[label("C"), label("G")], &[&[label("C")], &[label("G")]]), []);
    }

    #[test]
    fn the_experts_reading_offered_after_the_first_has_no_difference() {
        assert_eq!(compare(&[label("G")], &[&[label("F"), label("G")]]), []);
    }

    #[test]
    fn frames_that_differ_alike_make_one_stretch() {
        let found =
            compare(&[label("C"), label("G"), label("G")], &[&[label("C")], &[label("F")], &[label("F")]]);
        assert_eq!((found.len(), found[0].start, found[0].end), (1, 0.125, 0.375));
    }

    #[test]
    fn a_stretch_ends_where_the_best_reading_offered_changes() {
        let found = compare(&[label("G"), label("G")], &[&[label("F")], &[label("D")]]);
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn a_triad_beside_the_experts_seventh_is_defensible() {
        let seventh = chord("C", "G", Quality::DominantSeventh);
        let found = compare(&[seventh, label("G")], &[&[label("G")], &[label("G")]]);
        assert_eq!((found[0].verdict, found[0].reason), ("defensible", "seventh"));
    }

    #[test]
    fn the_best_reading_offered_after_the_first_gives_its_rank() {
        let seventh = chord("C", "G", Quality::DominantSeventh);
        let remote = chord("F#", "C#", Quality::Major);
        let triad = label("G");
        let found = compare(&[seventh, triad], &[&[remote, triad], &[remote, triad]]);
        assert_eq!(found[0].offered.as_ref().map(|offered| offered.rank), Some(1));
    }

    #[test]
    fn a_chord_in_a_remote_key_is_unexplained() {
        let found = compare(&[label("C")], &[&[chord("F#", "C#", Quality::Major)]]);
        assert_eq!(found[0].verdict, "unexplained");
    }

    #[test]
    fn music_with_no_reading_offered_is_unexplained_as_unread() {
        let found = compare(&[label("C")], &[&[]]);
        assert_eq!((found[0].verdict, found[0].reason), ("unexplained", "unread"));
    }
}
