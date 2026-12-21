//! The order of the readings offered at a moment (docs/design/listener-state.md, "The order of the readings
//! offered").
//!
//! The search decides which readings are offered and computes no score; the order is decided after, by
//! comparisons between the readings offered, each a preference that a source states between two hearings of the
//! same notes. A comparison looks at one thing in each reading, such as the notes it hears as chord tones, and
//! prefers the reading that stands better on it. The readings are put in order by the comparisons in turn: the
//! first comparison that tells two readings apart decides which comes first, and readings that no comparison tells
//! apart keep the order in which they were found, which expresses no preference. Ordering removes nothing: the
//! readings offered are the same in any order.
//!
//! Each comparison decides through one function that also says what it found, so that `harmo explain` reports the
//! reason from the same code that decides.

use crate::engine::rule::{Citation, Principle};
use crate::heard::Heard;
use crate::offers::added::figure::BEAT_LEVEL;
use crate::offers::config::OfferConfig;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::sources::TEMPERLEY_2001;
use crate::theory::label::Label;
use serde::Serialize;

/// A comparison between readings offered at one moment: a preference stated by a source.
pub struct Comparison {
    /// The comparison's id, `order.<name>`.
    pub id: &'static str,
    pub summary: &'static str,
    pub citations: &'static [Citation],
    /// The preference in a teacher's words, about the comparison's finding.
    pub principles: &'static [Principle],
    /// What measured the comparison's worth.
    pub provenance: &'static str,
}

/// Notes heard as chord tones rather than as notes outside the chord.
pub const CHORD_TONES: Comparison = Comparison {
    id: "order.chord_tones",
    summary: "Lists first the readings whose chord takes in more of the notes sounding on the moment's beat, up to \
              the report point, as chord tones: a reading that hears fewer of those notes as notes outside its \
              chord comes before one that hears more. Notes are counted once for each pitch class, and a note \
              enharmonic with a member counts as that member.",
    citations: &[Citation {
        source: TEMPERLEY_2001,
        locator: "pp. 153–154 (HPR 4: \"there is always a preference for considering events as chord-tones\")",
    }],
    principles: &[Principle {
        about: "chord_tones",
        text: "Listeners prefer to hear the notes that sound as belonging to the chord rather than as decorations \
               outside it, so the reading that takes in more of the notes on the beat is listed first.",
        citation: 0,
        pages: "pp. 153–154",
    }],
    provenance: "measured against main e253fb2d on tune, 975 pieces, judged two bars after each moment: an \
                 acceptable reading listed first at 52.6% of the frames against 36.2%, among the first two at 66.0% \
                 against 49.6%, among the first three at 73.5% against 59.5%, and 2.79 poor readings listed before \
                 the first acceptable one a moment against 3.90, every collection gaining; the readings offered the \
                 same at every frame",
};

/// Every comparison, in the order in which they decide: the first that tells two readings apart decides.
pub const COMPARISONS: &[Comparison] = &[CHORD_TONES];

/// What a comparison found in one reading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Standing {
    /// The comparison's id.
    pub comparison: &'static str,
    /// What it found, the `about` of its principle.
    pub kind: &'static str,
    /// The notes it looked at, one spelling for each pitch class, in the order first heard.
    pub notes: Vec<String>,
    /// Those of `notes` that the reading hears outside its chord.
    pub outside: Vec<String>,
}

/// The notes a moment's readings are compared on: those sounding in the moment's beat, from its onset to its end
/// or the report point, one spelling for each pitch class, in the order first heard.
pub struct BeatNotes {
    notes: Vec<Tpc>,
}

impl BeatNotes {
    pub fn of(heard: &Heard) -> BeatNotes {
        let (slices, now) = (heard.slices(), heard.now());
        let onset = (0..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(now);
        let end = (now + 1..=heard.last())
            .find(|&i| slices[i].metric_level >= BEAT_LEVEL)
            .unwrap_or(heard.last() + 1);
        let mut notes: Vec<Tpc> = Vec::new();
        for slice in &slices[onset..end] {
            for note in &slice.notes {
                if !notes.iter().any(|&seen| pitch_class(seen) == pitch_class(note.tpc)) {
                    notes.push(note.tpc);
                }
            }
        }
        BeatNotes { notes }
    }

    /// The notes given, as if they sounded on the moment's beat in this order: for tests.
    pub fn of_notes(notes: &[Tpc]) -> BeatNotes {
        let mut distinct: Vec<Tpc> = Vec::new();
        for &note in notes {
            if !distinct.iter().any(|&seen| pitch_class(seen) == pitch_class(note)) {
                distinct.push(note);
            }
        }
        BeatNotes { notes: distinct }
    }
}

/// Finds which notes of the beat the reading hears outside its chord: the finding and the quantity by which
/// `CHORD_TONES` decides, from the same code.
pub fn chord_tones(notes: &BeatNotes, label: &Label) -> Standing {
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let outside = notes.notes.iter().filter(|&&note| !members.contains(&pitch_class(note)));
    Standing {
        comparison: CHORD_TONES.id,
        kind: "chord_tones",
        notes: notes.notes.iter().map(|&n| crate::pitch::tpc_name(n)).collect(),
        outside: outside.map(|&n| crate::pitch::tpc_name(n)).collect(),
    }
}

/// How a reading stands on each comparison switched on, in the order they decide.
pub fn standings(notes: &BeatNotes, label: &Label, config: &OfferConfig) -> Vec<Standing> {
    let mut found = Vec::new();
    if config.order_chord_tones {
        found.push(chord_tones(notes, label));
    }
    found
}

/// Which of two standings on one comparison it prefers: `Less` where the first comes first.
fn prefers(a: &Standing, b: &Standing) -> std::cmp::Ordering {
    a.outside.len().cmp(&b.outside.len())
}

/// Which of two readings the comparisons put first, from their standings: the first comparison that tells them
/// apart decides; `Equal` where none does.
pub fn compare(a: &[Standing], b: &[Standing]) -> std::cmp::Ordering {
    a.iter()
        .zip(b)
        .map(|(a, b)| prefers(a, b))
        .find(|order| order.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// The comparison that puts `a` before or after `b`, where one tells them apart.
pub fn deciding<'s>(a: &'s [Standing], b: &[Standing]) -> Option<&'s Standing> {
    a.iter().zip(b).find(|(a, b)| prefers(a, b).is_ne()).map(|(a, _)| a)
}

/// Puts the readings offered at the moment heard in order by the comparisons (`compare`), keeping the order in
/// which they were found where no comparison tells two apart. Every reading given is returned.
pub fn ordered<T>(
    heard: &Heard,
    config: &OfferConfig,
    offered: Vec<T>,
    label: impl Fn(&T) -> Label,
) -> Vec<T> {
    if offered.len() < 2 || !config.order_chord_tones {
        return offered;
    }
    let notes = BeatNotes::of(heard);
    let mut standing: Vec<(Vec<Standing>, T)> =
        offered.into_iter().map(|item| (standings(&notes, &label(&item), config), item)).collect();
    standing.sort_by(|(a, _), (b, _)| compare(a, b));
    standing.into_iter().map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn tpc(name: &str) -> Tpc {
        tpc_from_name(name).expect("a note name")
    }

    fn label(root: &str, quality: Quality, bass: &str) -> Label {
        Label::new(Key::new(tpc("G"), Mode::Major), None, Chord::new(tpc(root), quality), tpc(bass))
    }

    /// Bach's chorale 1, m. 1, beat 3: F♯, A and D sound. V6 takes in all three, iii64 hears A outside it, and IV6
    /// hears all three outside it.
    #[test]
    fn readings_that_take_in_more_notes_as_chord_tones_come_first() {
        let notes = BeatNotes::of_notes(&[tpc("F#"), tpc("A"), tpc("D"), tpc("D")]);
        let four = label("C", Quality::Major, "E");
        let three = label("B", Quality::Minor, "F#");
        let five = label("D", Quality::Major, "F#");
        let readings = [four, three, five];
        let standing: Vec<Vec<Standing>> = readings.iter().map(|l| vec![chord_tones(&notes, l)]).collect();
        assert_eq!(standing[0][0].outside, ["F#", "A", "D"]);
        assert_eq!(standing[1][0].outside, ["A"]);
        assert!(standing[2][0].outside.is_empty());
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| compare(&standing[a], &standing[b]));
        assert_eq!(order, [2, 1, 0]);
        assert_eq!(deciding(&standing[2], &standing[1]).map(|s| s.comparison), Some(CHORD_TONES.id));
    }

    /// A note enharmonic with a member counts as that member, and readings no comparison tells apart keep their order.
    #[test]
    fn enharmonic_notes_are_members_and_ties_keep_their_order() {
        let notes = BeatNotes::of_notes(&[tpc("Gb"), tpc("D"), tpc("A")]);
        let five = label("D", Quality::Major, "D");
        let found = chord_tones(&notes, &five);
        assert!(found.outside.is_empty());
        let same = [vec![found.clone()], vec![found]];
        assert_eq!(compare(&same[0], &same[1]), std::cmp::Ordering::Equal);
        assert!(deciding(&same[0], &same[1]).is_none());
    }
}
