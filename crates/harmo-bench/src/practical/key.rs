//! The practical verdict on a label's key where no relation on the whole label makes it right or written
//! differently.

use crate::equivalence::detail::{JudgedReading, is_tonicized_around};
use crate::equivalence::{Credit, ExpertView};
use crate::practical::{Category, Kind, Nature};
use harmo::pitch::pitch_class;
use harmo::theory::chord::Quality;
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo::theory::pivot::can_pivot;

/// How a label's key stands against the expert's, the relations in the order they are tried.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyVerdict {
    /// The expert's key, or one that a convention of notation on the whole label counts as the expert's.
    Same,
    /// The expert's key spelled another way, such as B major for C-flat major: notation. Kostka, Payne and
    /// Almén (2023, p. 300): "no modulation has occurred because the keynote is unchanged".
    Respelled,
    /// The expert holds the label's key within the reach, and every chord from the frame to that place is common
    /// to both keys: the two place one change of key at different chords. Finding the point of modulation is
    /// "open to differing interpretations" (Kostka, Payne and Almén 2023, p. 304), among the chords diatonic in
    /// both keys (Burstein and Straus 2016, p. 371).
    Placement,
    /// One tonicizes where the other modulates, which is not clearly defined: "You could analyze this passage as
    /// tonicizing C or as modulating to C major" (Kostka, Payne and Almén 2023, pp. 298–299, 312). Both hear one passage,
    /// which the moment lies in, and one main key around it. So either:
    /// - the expert tonicizes the label's key in a passage that the moment lies in: within the reach the expert applies a
    ///   chord to its tonic, with only chords common to both keys up to it (`is_tonicized_around`);
    /// - or the reading tonicizes the expert's key where the expert modulates to it (`is_tonicized_by`): it applies a
    ///   chord to the expert's tonic within the reach and within the expert's own key area, its key is the main key from
    ///   the expert's view as well, held by the expert within the reach, since a tonicization is brief (no source says
    ///   how brief: the reach is `runner::PIVOT_LIMIT`), and no authentic cadence there confirms the
    ///   expert's key, since "a change of key is regarded as a tonicization if it is brief ... and not confirmed with a
    ///   cadence" (Burstein and Straus 2016, p. 374; Caplin 2024, pp. 588, 591);
    /// - or a relation on the whole label counts the two keys as a tonicization and a modulation.
    Tonicization,
    /// The relative key of the expert's, where the expert's labels within the reach hold an authentic cadence in
    /// it, the dominant followed by the tonic, and none in the expert's key. Relative keys share their signature (Kostka, Payne and Almén 2023,
    /// p. 11) and the chords of the natural minor, so the notes do not tell the two keys apart; a cadence is what
    /// confirms a modulation (Burstein and Straus 2016, p. 374; Caplin 2024, p. 588), and whether the music has
    /// modulated or only tonicized is "not clearly defined" (Kostka, Payne and Almén, p. 298). Where the
    /// expert's key is confirmed nearby as well, the cadences do not leave the key open. Without such a cadence no
    /// source accounts for the other key: minor music's "decided tendency to drift" toward
    /// its relative major (p. 105) concerns where the music goes, not how a passage is labelled.
    Relative,
    /// The expert's tonic in the other mode. The sources settle this only by a tendency: borrowed chords come
    /// mostly singly in a major key, and the minor tonic "more often in longer passages in the parallel minor"
    /// (Kostka, Payne and Almén 2023, p. 362). A change of mode is not a modulation (p. 300).
    Parallel,
    Unexplained,
}

impl KeyVerdict {
    /// Returns what the sources say of the difference, or `None` for the expert's key or an unexplained one.
    pub fn nature(self) -> Option<Nature> {
        match self {
            KeyVerdict::Same | KeyVerdict::Unexplained => None,
            KeyVerdict::Respelled => Some(Nature::Notation),
            KeyVerdict::Placement | KeyVerdict::Tonicization | KeyVerdict::Relative => Some(Nature::Open),
            KeyVerdict::Parallel => Some(Nature::Tendency),
        }
    }

    /// Returns the kind of a label whose chord is the expert's and whose key stands so.
    pub fn kind(self) -> Kind {
        match self {
            KeyVerdict::Same => Kind::SameChord,
            KeyVerdict::Respelled => Kind::KeyRespelled,
            KeyVerdict::Placement => Kind::KeyPlacement,
            KeyVerdict::Tonicization => Kind::KeyTonicization,
            KeyVerdict::Parallel => Kind::KeyParallel,
            KeyVerdict::Relative => Kind::KeyRelative,
            KeyVerdict::Unexplained => Kind::UnexplainedKey,
        }
    }
}

/// What a key is judged as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Judged {
    /// The key of a whole reading.
    Whole,
    /// A key alone, offered with a reading of the moment's chord in it.
    Alone,
    /// A key alone, offered with no reading of the moment's chord in it, such as a key offered by layer that no
    /// hypothesis offered holds.
    Bare,
}

/// Returns how the key of the reading's label at the frame stands against the expert's, for a whole reading.
/// Both must give a label there. The reach is that of the pivot equivalence.
/// A relative or respelled key is judged by its relation only where `related` allows it.
pub fn key_verdict(view: &ExpertView, reading: &JudgedReading, frame: usize, related: bool) -> KeyVerdict {
    key_relation(view, reading, frame, (related, Judged::Whole))
}

/// Returns how the key of the reading's label at the frame stands against the expert's, judged as `judged` says.
/// A key judged alone is held whatever the chord, so it is defensible in fewer ways than a whole reading:
/// - The other mode counts only as the parallel minor of the expert's major key, where the expert's chord borrows
///   from it, since mixture borrows chords from the parallel minor into a major key (Kostka, Payne and Almén 2023,
///   p. 357), the tendency of p. 362 concerns such borrowed chords, and a passage stays mainly in its own mode
///   (p. 381).
/// - A key offered with no reading of the moment's chord in it counts as a change of key placed at another chord, or
///   as a tonicization, only from the labels up to the moment.
pub fn key_relation(
    view: &ExpertView,
    reading: &JudgedReading,
    frame: usize,
    (related, judged): (bool, Judged),
) -> KeyVerdict {
    let (Some(label), Some(truth)) = (reading.label_at(frame), view.labels[frame]) else {
        return KeyVerdict::Unexplained;
    };
    let reach = view.judging.pivot_frames;
    let after = if judged == Judged::Bare { 0 } else { reach };
    let span = (frame, reach, after);
    if label.key == truth.key {
        KeyVerdict::Same
    } else if related && is_respelled(label.key, truth.key) {
        KeyVerdict::Respelled
    } else if let Some(credit) = view.key_credit_in(reading, frame) {
        credited(credit)
    } else if is_placed_elsewhere(view.labels, &label, truth.key, span) {
        KeyVerdict::Placement
    } else if is_tonicized_around(view.labels, label.key, span)
        || is_tonicized_by(view, reading, (label.key, truth.key), span)
    {
        KeyVerdict::Tonicization
    } else if related
        && is_relative(label.key, truth.key)
        && is_confirmed_alone(view.labels, label.key, truth.key, span)
    {
        KeyVerdict::Relative
    } else if is_other_mode(label.key, &truth, judged) {
        KeyVerdict::Parallel
    } else {
        KeyVerdict::Unexplained
    }
}

/// Reports whether the reading tonicizes the expert's key where the expert modulates to it, given the reading's key and the
/// expert's (`KeyVerdict::Tonicization`).
fn is_tonicized_by(
    view: &ExpertView,
    reading: &JudgedReading,
    (home, key): (Key, Key),
    span: (usize, usize, usize),
) -> bool {
    let (frame, before, after) = span;
    let near = frame.saturating_sub(before)..(frame + after + 1).min(view.labels.len());
    let is_held = view.labels[near].iter().flatten().any(|label| label.key == home);
    let Some((area, _, _)) = view.equivalents.key_changes().around(frame).filter(|_| is_held) else {
        return false;
    };
    let in_area = (frame, before.min(frame - area.start), after.min(area.end - 1 - frame));
    !has_cadence_near(view.labels, key, span, true) && reading.tonicizes_near(key, in_area)
}

/// Returns the verdict on a key that a relation on the whole label counts as the expert's or as an answer to an
/// open question about the expert's.
fn credited(credit: Credit) -> KeyVerdict {
    match credit {
        _ if credit.nature() == Nature::Notation => KeyVerdict::Same,
        Credit::Pivot => KeyVerdict::Placement,
        _ => KeyVerdict::Tonicization,
    }
}

/// Returns the category of the key alone of the reading's label at the frame, or `None` where the expert
/// gives no label: right where it is the expert's key, and otherwise the category of its relation to the expert's
/// key as `judged` admits it, or unexplained where it stands in none or the reading gives no label.
pub fn key_category(
    view: &ExpertView,
    reading: &JudgedReading,
    frame: usize,
    judging: (bool, Judged),
) -> Option<Category> {
    let truth = view.labels.get(frame).copied().flatten()?;
    let Some(label) = reading.label_at(frame) else {
        return Some(Category::Unexplained);
    };
    if label.key == truth.key {
        return Some(Category::Right);
    }
    Some(match key_relation(view, reading, frame, judging) {
        KeyVerdict::Same => Category::Rewritten,
        verdict => verdict.nature().map_or(Category::Unexplained, Nature::category),
    })
}

/// Reports whether `label` is the expert's tonic in the other mode, as `judged` admits: for a key judged alone, only
/// the parallel minor of a major key, where the expert's chord borrows from it.
fn is_other_mode(label: Key, truth: &Label, judged: Judged) -> bool {
    let expert = truth.key;
    let is_borrowed = label.mode == Mode::Minor && expert.mode == Mode::Major && borrows_from_minor(truth);
    label.tonic == expert.tonic && (judged == Judged::Whole || is_borrowed)
}

/// Reports whether the chord of a label in a major key borrows from its parallel minor: whether it holds the minor
/// third or the minor sixth above the tonic, the notes that the minor mode lends to the chords of mixture, such as
/// iv, ii°, ♭VI and vii°7 (Kostka, Payne and Almén 2023, p. 357). The minor seventh is left out, since a chord applied
/// to IV holds it as well.
fn borrows_from_minor(label: &Label) -> bool {
    let lent = [label.key.tonic - 3, label.key.tonic - 4].map(pitch_class);
    label.chord().members().any(|member| lent.contains(&pitch_class(member)))
}

/// Reports whether one key is the relative major or minor of the other.
/// The minor tonic lies three fifths above the major tonic.
fn is_relative(a: Key, b: Key) -> bool {
    let is_minor_of = |minor: Key, major: Key| {
        minor.mode == Mode::Minor && major.mode == Mode::Major && minor.tonic == major.tonic + 3
    };
    is_minor_of(a, b) || is_minor_of(b, a)
}

/// Reports whether the labels within the span hold an authentic cadence in `key` and none in `other`, so that
/// only `key` is confirmed nearby.
fn is_confirmed_alone(labels: &[Option<Label>], key: Key, other: Key, span: (usize, usize, usize)) -> bool {
    has_cadence_near(labels, key, span, false) && !has_cadence_near(labels, other, span, false)
}

/// Reports whether the labels within the span hold an authentic cadence in `key`: a major triad or dominant
/// seventh chord on its dominant followed by its tonic triad, which in minor may be major, the Picardy third.
/// Kostka, Payne and Almén admit inverted chords in an imperfect authentic cadence (2023, p. 146); with
/// `root_position`, both chords are in root position, as Caplin requires of the cadence that confirms a key: a tonic
/// reached from an inverted dominant is not a cadence in its key (2024, pp. 23, 31; p. 121, note 198).
fn has_cadence_near(
    labels: &[Option<Label>],
    key: Key,
    (frame, before, after): (usize, usize, usize),
    root_position: bool,
) -> bool {
    let tonic = pitch_class(key.tonic);
    let is_placed = |l: &Label| !root_position || l.inversion == 0;
    let is_dominant = |l: &Label| {
        pitch_class(l.root) == pitch_class(key.tonic + 1)
            && matches!(l.quality, Quality::Major | Quality::DominantSeventh)
            && is_placed(l)
    };
    let is_tonic = |l: &Label| {
        pitch_class(l.root) == tonic
            && (l.quality == Quality::Major || key.mode == Mode::Minor && l.quality == Quality::Minor)
            && is_placed(l)
    };
    let end = (frame + after + 1).min(labels.len());
    (frame.saturating_sub(before).max(1)..end)
        .any(|at| labels[at].is_some_and(|l| is_tonic(&l)) && labels[at - 1].is_some_and(|l| is_dominant(&l)))
}

/// Reports whether the two keys sound the same and are spelled differently.
fn is_respelled(a: Key, b: Key) -> bool {
    a.mode == b.mode && a.tonic != b.tonic && pitch_class(a.tonic) == pitch_class(b.tonic)
}

/// Reports whether the expert holds the label's key at some frame of the span, and the label's chord and each
/// chord the expert names from the frame to the nearest such frame are diatonic in both keys.
fn is_placed_elsewhere(
    labels: &[Option<Label>],
    label: &Label,
    expert: Key,
    span: (usize, usize, usize),
) -> bool {
    let (frame, before, after) = span;
    let is_common = |l: &Label| can_pivot(l.chord(), expert, label.key);
    let holds = |at: usize| labels[at].is_some_and(|l| l.key == label.key);
    let later = (frame..(frame + after + 1).min(labels.len())).find(|&at| holds(at));
    let earlier = (frame.saturating_sub(before)..frame).rev().find(|&at| holds(at));
    let between = |at: usize| if at > frame { frame..at } else { at + 1..frame + 1 };
    let is_common_run = |at: usize| labels[between(at)].iter().flatten().all(is_common);
    is_common(label) && [earlier, later].into_iter().flatten().any(is_common_run)
}
