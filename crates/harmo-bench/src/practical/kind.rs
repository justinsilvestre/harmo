//! How a practical verdict was reached: the relation between a reading's label and an expert's that decides it.

use crate::practical::Category;
use serde::Serialize;

/// How a verdict was reached, in the order of the report's rows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize)]
pub enum Kind {
    /// The main expert's label.
    Exact,
    /// Another expert's label, where the main expert's differs.
    SecondExpert,
    /// The main expert's label written another way, by a convention of notation on the whole label.
    Equivalent,
    /// Another expert's label written another way, where the main expert's is not.
    EquivalentSecond,
    /// The expert's label in the same key spelled another way, such as B major for C-flat major.
    KeyRespelled,
    /// Another answer to a question that the sources leave open, by a relation on the whole label.
    Open,
    /// The expert's chord in a key that the expert holds nearby, with only chords common to both keys between:
    /// a change of key placed at another chord.
    KeyPlacement,
    /// The expert's chord in a key that one reading tonicizes nearby where the other modulates.
    KeyTonicization,
    /// The expert's chord in the relative key of the expert's, where a cadence in that key is heard nearby.
    KeyRelative,
    /// The expert's chord over another bass, which is the lowest note sounding under another.
    ChordBass,
    /// The expert's chord with or without its seventh, as the notes allow.
    ChordSeventh,
    /// The dominant against the leading-tone chord of the same tonic.
    ChordDominant,
    /// The subdominant with its added sixth against the seventh chord on the supertonic, or the reverse.
    ChordAddedSixth,
    /// Another chord that fits the notes as well as the expert's, where the notes state no chord.
    ChordImplied,
    /// The key and the chord both differ, each in one of the ways above.
    /// The refinement in use counts such a label as unexplained, so no frame has this kind.
    KeyAndChord,
    /// The expert's chord in the expert's key with another numeral, such as V/IV against I. The sources state a
    /// tendency: V/IV sounds like I, so composers "most often use V7/IV", and V/VI "would usually be analyzed as
    /// III" (Kostka, Payne and Almén 2023, p. 257).
    SameChord,
    /// The expert's chord in the other mode of the expert's tonic.
    KeyParallel,
    /// A relation on the whole label that no source supports, such as the expert's label a little earlier.
    Unsourced,
    /// Another chord that fits the notes as well as the expert's, where the notes state one: no source.
    ChordFit,
    /// The key and the chord both differ, each in one of the ways above, which takes two answers.
    KeyAndChordApart,
    /// The key differs in none of the ways above; the chord is the expert's or differs in one of them.
    UnexplainedKey,
    /// The chord differs in none of the ways above; the key is the expert's or differs in one of them.
    UnexplainedChord,
    /// The key and the chord both differ in none of the ways above.
    UnexplainedKeyAndChord,
    /// The reading gives no label where the expert gives one.
    Unread,
}

pub const KINDS: [Kind; 24] = [
    Kind::Exact,
    Kind::SecondExpert,
    Kind::Equivalent,
    Kind::EquivalentSecond,
    Kind::KeyRespelled,
    Kind::Open,
    Kind::KeyPlacement,
    Kind::KeyTonicization,
    Kind::KeyRelative,
    Kind::ChordBass,
    Kind::ChordSeventh,
    Kind::ChordDominant,
    Kind::ChordAddedSixth,
    Kind::ChordImplied,
    Kind::KeyAndChord,
    Kind::SameChord,
    Kind::KeyParallel,
    Kind::Unsourced,
    Kind::ChordFit,
    Kind::KeyAndChordApart,
    Kind::UnexplainedKey,
    Kind::UnexplainedChord,
    Kind::UnexplainedKeyAndChord,
    Kind::Unread,
];

impl Kind {
    pub fn category(self) -> Category {
        match self {
            Kind::Exact | Kind::SecondExpert => Category::Right,
            Kind::Equivalent | Kind::EquivalentSecond | Kind::KeyRespelled => Category::Rewritten,
            Kind::SameChord | Kind::KeyParallel => Category::Tendency,
            Kind::Unsourced
            | Kind::ChordFit
            | Kind::KeyAndChordApart
            | Kind::UnexplainedKey
            | Kind::UnexplainedChord
            | Kind::UnexplainedKeyAndChord
            | Kind::Unread => Category::Unexplained,
            _ => Category::Defensible,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Exact => "the main expert's label",
            Kind::SecondExpert => "another expert's label",
            Kind::Equivalent => "the main expert's label in another notation",
            Kind::EquivalentSecond => "another expert's label in another notation",
            Kind::KeyRespelled => "key: the same key spelled another way",
            Kind::Open => "an open question, on the whole label",
            Kind::KeyPlacement => "key: a change of key placed elsewhere",
            Kind::KeyTonicization => "key: tonicization against modulation",
            Kind::ChordBass => "chord: the lowest note sounding as the bass",
            Kind::ChordSeventh => "chord: with or without the seventh",
            Kind::ChordDominant => "chord: V against vii",
            Kind::ChordAddedSixth => "chord: IV with an added sixth against ii65",
            Kind::ChordImplied => "chord: another implied harmony where the notes state no chord",
            Kind::KeyAndChord => "key and chord, each defensible",
            Kind::SameChord => "same key and chord, another numeral",
            Kind::KeyParallel => "key: the other mode of the same tonic",
            Kind::KeyRelative => "key: the relative key, confirmed by a cadence",
            Kind::Unsourced => "a relation on the whole label without a source",
            Kind::ChordFit => "chord: another chord that fits the notes as well, without a source",
            Kind::KeyAndChordApart => "key and chord, each by another relation",
            Kind::UnexplainedKey => "key",
            Kind::UnexplainedChord => "chord",
            Kind::UnexplainedKeyAndChord => "key and chord",
            Kind::Unread => "no label",
        }
    }

    /// Names the kind for other programs, such as the viewer, in lower case with hyphens.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Exact => "exact",
            Kind::SecondExpert => "second-expert",
            Kind::Equivalent => "equivalent",
            Kind::EquivalentSecond => "equivalent-second",
            Kind::KeyRespelled => "key-respelled",
            Kind::Open => "open",
            Kind::KeyPlacement => "key-placement",
            Kind::KeyTonicization => "key-tonicization",
            Kind::ChordBass => "chord-bass",
            Kind::ChordSeventh => "chord-seventh",
            Kind::ChordDominant => "chord-dominant",
            Kind::ChordAddedSixth => "chord-added-sixth",
            Kind::ChordImplied => "chord-implied",
            Kind::KeyAndChord => "key-and-chord",
            Kind::SameChord => "same-chord",
            Kind::KeyParallel => "key-parallel",
            Kind::KeyRelative => "key-relative",
            Kind::Unsourced => "unsourced",
            Kind::ChordFit => "chord-fit",
            Kind::KeyAndChordApart => "key-and-chord-apart",
            Kind::UnexplainedKey => "unexplained-key",
            Kind::UnexplainedChord => "unexplained-chord",
            Kind::UnexplainedKeyAndChord => "unexplained-key-and-chord",
            Kind::Unread => "unread",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    /// Reports whether the kind rests on a relation on the whole label, which the label's credit names.
    pub fn is_credited(self) -> bool {
        matches!(self, Kind::Equivalent | Kind::EquivalentSecond | Kind::Open | Kind::Unsourced)
    }

    /// Returns the kind to report when the verdict comes from an expert other than the main one.
    pub fn from_another_expert(self) -> Kind {
        match self {
            Kind::Exact => Kind::SecondExpert,
            Kind::Equivalent => Kind::EquivalentSecond,
            kind => kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_listed_in_the_order_of_their_indices() {
        assert!(KINDS.iter().enumerate().all(|(index, kind)| kind.index() == index));
    }

    #[test]
    fn kinds_are_listed_by_category() {
        assert!(KINDS.windows(2).all(|pair| pair[0].category() <= pair[1].category()));
    }

    #[test]
    fn another_experts_exact_label_is_right() {
        assert_eq!(Kind::Exact.from_another_expert().category(), Category::Right);
    }
}
