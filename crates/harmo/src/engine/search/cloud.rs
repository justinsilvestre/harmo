//! Unsettled readings in the search that holds hypotheses by evidence (on trial, `--cloud-keys 1`,
//! `--cloud-chords 1`).
//!
//! Where the notes so far do not tell readings apart, the search holds them as one unsettled reading rather than
//! as rivals that each open what follows:
//! - **an unsettled key**: a key entered at the start of the piece, or by a change of key, stays unsettled until
//!   its tonic arrives after its dominant, a sign of the key (Kostka, Payne and Almén 2023, pp. 298, 304;
//!   Caplin 2024, p. 588). Hypotheses that read the same chords and whose keys are unsettled form one group.
//! - **an unsettled chord**: chords heard over the same history, from the same slice, over the same bass, whose
//!   members heard so far are the same pitches, are not yet told apart by the notes (Kostka, Payne and Almén 2023,
//!   pp. 43, 121: a chord is identified by the notes that sound). They form one group until a note heard as a
//!   member of one is not a member heard of the other.
//!
//! Every member of a group is held and extended, so that each keeps its own key and chord, and its numeral, and
//! scores as before. What the group changes is what follows: only its best-scoring member opens new segments in
//! any key; the best member in each other key of the group opens new segments in its own key only, so that the
//! key it holds goes on; the others open none. A member sharpens out of the group as soon as the notes tell it
//! apart: its key settles, or its chord hears another member.

use crate::engine::model::{Category, ChordSegment, KeyHypothesisId, KeySegment, Reading};
use crate::engine::moment::Moment;
use crate::engine::search::Config;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::pitch::pitch_class;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::Key;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// Marks a stored hypothesis whose key is unsettled.
pub const UNSETTLED: u8 = 1;
/// Marks a stored hypothesis that opens new segments in its own key only.
pub const OWN_KEY: u8 = 2;
/// Marks a stored hypothesis that opens no new segments.
pub const DORMANT: u8 = 4;

/// Returns, for each held hypothesis in order, its marks: whether its key is unsettled and which new segments
/// it may open; and the position of the best member of its group, its own where it has none.
pub fn marks(
    pending: &Pending,
    moment: &Moment,
    held: &[PendingKeyHypothesis],
    config: &Config,
) -> (Vec<u8>, Vec<usize>) {
    let unsettled: Vec<bool> = held.iter().map(|h| is_unsettled(pending, moment, h)).collect();
    let mut joined = Joined::new(held.len());
    let mut first_with: HashMap<u64, usize> = HashMap::new();
    for (index, h) in held.iter().enumerate() {
        let common = config.cloud_keys_common && h.unit.category == Category::Diatonic;
        let key_open = (unsettled[index] || common) && config.cloud_keys;
        let mut keys: Vec<u64> = group_of(pending, h, key_open, config.cloud_chords).into_iter().collect();
        if config.cloud_changes {
            keys.extend(change_groups(pending, moment, h, key_open));
        }
        for key in keys {
            let first = *first_with.entry(key).or_insert(index);
            joined.join(first, index);
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for index in 0..held.len() {
        groups.entry(joined.root(index)).or_default().push(index);
    }
    let mut marks: Vec<u8> = unsettled.iter().map(|&u| if u { UNSETTLED } else { 0 }).collect();
    let mut carriers: Vec<usize> = (0..held.len()).collect();
    for members in groups.values().filter(|members| members.len() > 1) {
        let best = mark_group(pending, held, members, &mut marks, config.cloud_keys_own);
        members.iter().for_each(|&m| carriers[m] = best);
    }
    (marks, carriers)
}

/// Marks every member of a group but its best as opening in its own key only, if it is the best in its key, or
/// as opening nothing.
fn mark_group(
    pending: &Pending,
    held: &[PendingKeyHypothesis],
    members: &[usize],
    marks: &mut [u8],
    own_key: bool,
) -> usize {
    let mut ranked = members.to_vec();
    ranked.sort_by(|&a, &b| pending.score(&held[b]).total_cmp(&pending.score(&held[a])));
    let mut keys_seen: Vec<Key> = Vec::new();
    for (rank, &index) in ranked.iter().enumerate() {
        let key = held[index].unit.key;
        if rank > 0 {
            marks[index] |= if !own_key || keys_seen.contains(&key) { DORMANT } else { OWN_KEY };
        }
        keys_seen.push(key);
    }
    ranked[0]
}

/// Returns the group of a held hypothesis, or `None` where nothing about it is unsettled.
fn group_of(pending: &Pending, h: &PendingKeyHypothesis, key_open: bool, chord_open: bool) -> Option<u64> {
    let chord_hypothesis = pending.chord.get(h.reads);
    let segment = chord_hypothesis.unit;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    match (key_open, chord_open) {
        (false, false) => return None,
        (true, false) => (0u8, h.reads.0).hash(&mut hasher),
        (true, true) => (1u8, chord_hypothesis.previous, heard_pitches(&segment)).hash(&mut hasher),
        (false, true) => (2u8, h.previous, h.unit.key, heard_pitches(&segment)).hash(&mut hasher),
    }
    Some(hasher.finish())
}

/// Returns the group of a hypothesis whose last change of chord the notes have not yet shown: since its segment
/// began, no note struck is a member of its chord and not of the chord before, or the reverse. It is grouped
/// with the hypotheses that hear the chord before go on, and with the others that changed from it with notes as
/// silent on the change, as a segment held longer and one that changes chord are two levels of detail of the
/// same music until the notes tell them apart (Burstein and Straus 2016, pp. 330–331). A hypothesis whose
/// segment no other could have changed from is grouped under its own segment.
fn change_groups(pending: &Pending, moment: &Moment, h: &PendingKeyHypothesis, key_open: bool) -> Vec<u64> {
    let chord_hypothesis = pending.chord.get(h.reads);
    let segment = chord_hypothesis.unit;
    let layers = moment.layers;
    let own = KeySegment { heard: segment, function: h.unit };
    let mut groups = vec![segment_group(&own, (h.previous, chord_hypothesis.previous), key_open)];
    if h.previous != KeyHypothesisId::NONE {
        let before = layers.segment(h.previous);
        if is_change_unshown(moment, &before.heard, &segment) {
            let histories =
                (layers.key.get(h.previous).previous, layers.chord_hypothesis_of(h.previous).previous);
            groups.push(segment_group(&before, histories, key_open));
        }
    }
    groups
}

/// Returns the group of the hypotheses that hear a segment, from where it began, after the given histories in
/// the key and chord layers; the key layer's is left out where the key is open.
fn segment_group(
    segment: &KeySegment,
    (history, chord_history): (KeyHypothesisId, crate::engine::model::ChordHypothesisId),
    key_open: bool,
) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    3u8.hash(&mut hasher);
    (segment.heard.start, segment.heard.chord, pitch_class(segment.heard.bass_tpc())).hash(&mut hasher);
    if key_open {
        chord_history.hash(&mut hasher);
    } else {
        (history, segment.function).hash(&mut hasher);
    }
    hasher.finish()
}

/// Hypotheses joined into groups, each group named by one of its members.
struct Joined {
    parents: Vec<usize>,
}

impl Joined {
    fn new(count: usize) -> Joined {
        Joined { parents: (0..count).collect() }
    }

    fn root(&mut self, mut index: usize) -> usize {
        while self.parents[index] != index {
            self.parents[index] = self.parents[self.parents[index]];
            index = self.parents[index];
        }
        index
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.parents[a] = b;
    }
}

/// Reports whether no note struck since a segment began, up to the moment's slice, is a member of its chord and
/// not of the chord before, or the reverse.
fn is_change_unshown(moment: &Moment, before: &ChordSegment, segment: &ChordSegment) -> bool {
    let start = segment.start as usize;
    let slices = &moment.slices[start..=moment.index];
    let struck = slices
        .iter()
        .enumerate()
        .flat_map(|(i, slice)| slice.notes.iter().filter(move |note| i == 0 || note.attacked));
    let is_member = |chord: Chord, tpc| chord.member_index_enharmonic(tpc).is_some();
    struck.into_iter().all(|note| is_member(segment.chord, note.tpc) == is_member(before.chord, note.tpc))
}

/// Returns what the notes have shown of a segment's chord: where it began, its bass's pitch class and the
/// pitch classes of the members heard.
fn heard_pitches(segment: &ChordSegment) -> (u32, u8, u16) {
    let members = segment.chord.members().enumerate();
    let heard = members.filter(|&(i, _)| segment.has_heard_member(i));
    let pitches = heard.fold(0u16, |set, (_, tpc)| set | 1 << pitch_class(tpc));
    (segment.start, pitch_class(segment.bass_tpc()), pitches)
}

/// Reports whether a held hypothesis's key is unsettled: entered at the start of the piece or by a change of key,
/// and its tonic not yet arrived after its dominant.
fn is_unsettled(pending: &Pending, moment: &Moment, h: &PendingKeyHypothesis) -> bool {
    let layers = moment.layers;
    if h.parent == KeyHypothesisId::NONE {
        return true;
    }
    let parent_unsettled = layers.cloud.get(h.parent.0 as usize).is_some_and(|m| m & UNSETTLED != 0);
    if h.parent != h.previous {
        return parent_unsettled;
    }
    opens_unsettled(parent_unsettled, &layers.segment(h.parent).reading(), &pending.segment(h).reading())
}

/// Reports whether a new segment read as `next` after one read as `before` holds an unsettled key, given whether
/// the key held before it was unsettled.
pub fn opens_unsettled(parent_unsettled: bool, before: &Reading, next: &Reading) -> bool {
    if is_tonic_after_dominant(before, next) {
        return false;
    }
    parent_unsettled || before.function.key != next.function.key
}

/// Reports whether a reading is its key's tonic after a dominant of that key.
fn is_tonic_after_dominant(before: &Reading, next: &Reading) -> bool {
    let key = next.function.key;
    let is_tonic = next.chord.root == key.tonic && next.function.tonicized.is_none();
    is_tonic && is_dominant_of(before.chord, key)
}

/// Reports whether the chord is a dominant of the key: a major triad or dominant seventh on its fifth degree, or a
/// diminished triad or seventh chord on its leading tone.
fn is_dominant_of(chord: Chord, key: Key) -> bool {
    match chord.quality {
        Quality::Major | Quality::DominantSeventh => chord.root == key.tonic + 1,
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
            chord.root == key.tonic + 5
        }
        _ => false,
    }
}

/// Reports whether a hypothesis held with `marks` may open a new segment in `key` after it, `own` being the key
/// it holds.
pub fn may_open(marks: u8, own: Option<Key>, key: Key) -> bool {
    if marks & DORMANT != 0 {
        return false;
    }
    marks & OWN_KEY == 0 || own == Some(key)
}

/// Prints one line of what a slice holds: how many hypotheses (and how many before the safety stop), how many
/// open new segments in any key, in their own key only and none, and how many distinct keys and readings.
pub fn count(pending: &Pending, held: &[PendingKeyHypothesis], marks: &[u8], before_stop: Option<usize>) {
    let with = |bit: u8| marks.iter().filter(|&&m| m & bit != 0).count();
    let keys: std::collections::HashSet<Key> = held.iter().map(|h| h.unit.key).collect();
    let readings: std::collections::HashSet<_> = held
        .iter()
        .map(|h| {
            let s = pending.chord.get(h.reads).unit;
            (s.chord, s.bass_tpc(), h.unit, s.start)
        })
        .collect();
    eprintln!(
        "cloudcount held {} before_stop {} own {} dormant {} unsettled {} keys {} readings {} chord_paths {}",
        held.len(),
        before_stop.unwrap_or(held.len()),
        with(OWN_KEY),
        with(DORMANT),
        with(UNSETTLED),
        keys.len(),
        readings.len(),
        held.iter().map(|h| h.reads.0).collect::<std::collections::HashSet<u32>>().len()
    );
}

/// Leaves out the held hypotheses marked as opening nothing, with their marks.
pub fn without_dormant(
    held: Vec<PendingKeyHypothesis>,
    marks: Vec<u8>,
) -> (Vec<PendingKeyHypothesis>, Vec<u8>) {
    if marks.is_empty() {
        return (held, marks);
    }
    held.into_iter().zip(marks).filter(|(_, m)| m & DORMANT == 0).unzip()
}

/// Prints how what a slice holds divides: distinct chord paths (chord hypotheses read), readings, and the
/// histories of each reading with what tells them apart (see `evidence::trace_histories`).
pub fn trace(
    pending: &Pending,
    moment: &Moment,
    held: &[PendingKeyHypothesis],
    rules: &crate::engine::ruleset::RuleSet,
) {
    let paths: std::collections::HashSet<u32> = held.iter().map(|h| h.reads.0).collect();
    let readings: std::collections::HashSet<_> = held.iter().map(|h| (h.reads.0, h.unit)).collect();
    eprintln!(
        "cloudtrace slice {} held {} chord_paths {} readings_on_paths {}",
        moment.index,
        held.len(),
        paths.len(),
        readings.len()
    );
    let scored: Vec<(f32, PendingKeyHypothesis)> = held.iter().map(|h| (pending.score(h), *h)).collect();
    crate::engine::search::evidence::trace_histories(
        pending,
        moment,
        &scored,
        &crate::engine::search::onward::Readers::of(rules),
    );
}
