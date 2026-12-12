//! A count of why the states held after each slice hold the chords they do, printed with `HARMO_LISTENER_CHORDS`
//! set. Each state's chord is classed by what keeps it (`ChordKind`), and, apart from that, by whether another
//! chord held over the same bass has the same members heard, so that the two are options of one unsettled
//! reading. For each kind it counts the states, the chords and the readings, how long the chords have been
//! held, and which event ended the chords that left play at the slice.
//!
//! It is for diagnosis, and reads the search without changing it.

use super::merge::Held;
use super::reading::reading_of;
use crate::engine::model::{ChordSegment, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::search::pending::Pending;
use crate::heard::Heard;
use crate::pitch::pitch_class;
use crate::rules::chord::condition::Ruled;
use crate::rules::chord::condition::stated::Missing;
use crate::rules::chord::contradiction::states_no_chord;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// Why a held state's chord is held at a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChordKind {
    /// Another chord stated by the notes is in play over a passing, neighbor or held bass (decision 9).
    Kept,
    /// The notes around the slice state no chord, so the chord is one the line may imply (decision 13).
    Implied,
    /// Every note sounding is a member: the notes state the chord now.
    Stated,
    /// The chord opens at the slice with notes outside it sounding, taken as nonchord tones.
    Entered,
    /// The chord began earlier and notes outside it sound now: nothing has contradicted it since.
    Carried,
}

const KINDS: [ChordKind; 5] =
    [ChordKind::Kept, ChordKind::Implied, ChordKind::Stated, ChordKind::Entered, ChordKind::Carried];

/// Returns why the segment's chord is held at slice `index`.
pub fn kind_of(segment: &ChordSegment, slices: &[Slice], index: usize) -> ChordKind {
    if segment.listening.change.is_some() {
        return ChordKind::Kept;
    }
    if states_no_chord(slices, index) {
        return ChordKind::Implied;
    }
    let is_member = |tpc| segment.chord.member_index_enharmonic(tpc).is_some();
    match (slices[index].notes.iter().all(|note| is_member(note.tpc)), segment.start as usize == index) {
        (true, _) => ChordKind::Stated,
        (false, true) => ChordKind::Entered,
        (false, false) => ChordKind::Carried,
    }
}

/// The pitch classes of the members heard and the bass: chords held with the same are options of one
/// unsettled reading.
pub fn options_key(segment: &ChordSegment) -> (u16, u8) {
    let heard = segment
        .chord
        .members()
        .enumerate()
        .filter(|&(i, _)| segment.has_heard_member(i))
        .fold(0u16, |set, (_, tpc)| set | 1 << pitch_class(tpc));
    (heard, pitch_class(segment.bass_tpc()))
}

/// Returns the kind of the chord that a hypothesis heard holds at the moment heard, with what makes its options
/// one reading (`options_key`), from the hypothesis it grew from at that moment.
pub fn kind_heard(heard: &Heard, hypothesis: KeyHypothesisId) -> Option<(ChordKind, (u16, u8))> {
    let (now, limit) = (heard.now(), heard.first_stored_after(heard.now()));
    let mut id = hypothesis;
    while id.0 >= limit {
        id = heard.parent_of(id);
        if id == KeyHypothesisId::NONE {
            return None;
        }
    }
    let segment = heard.segment(id).heard;
    Some((kind_of(&segment, heard.slices(), now), options_key(&segment)))
}

type Lineage = (Chord, u32);

#[derive(Default)]
struct Memo {
    piece: usize,
    held: HashMap<Lineage, ChordKind>,
    ruled: HashMap<Lineage, HashSet<Ruled>>,
}

thread_local! {
    static MEMO: RefCell<Memo> = RefCell::new(Memo::default());
}

/// Notes why the notes ruled out each chord segment that went on to the slice, for the count to name the event
/// that ended the chords that leave play.
pub fn note_ruled(pending: &Pending, ruled: &[Option<Ruled>]) {
    if std::env::var_os("HARMO_LISTENER_CHORDS").is_none() {
        return;
    }
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        memo.ruled.clear();
        for (hypothesis, ruled) in pending.chord.hypotheses.iter().zip(ruled) {
            if let Some(ruled) = ruled {
                let lineage = (hypothesis.unit.chord, hypothesis.unit.start);
                memo.ruled.entry(lineage).or_default().insert(*ruled);
            }
        }
    });
}

/// Prints the count for the slice.
pub fn report(pending: &Pending, moment: &Moment, held: &[Held]) {
    if std::env::var_os("HARMO_LISTENER_CHORDS").is_none() {
        return;
    }
    let piece = std::ptr::from_ref(moment.layers) as usize ^ moment.slices.as_ptr() as usize;
    let (slices, index) = (moment.slices, moment.index);
    let segments: Vec<ChordSegment> = held.iter().map(|h| pending.segment(&h.hypothesis).heard).collect();
    let kinds: Vec<ChordKind> = segments.iter().map(|s| kind_of(s, slices, index)).collect();
    let mut chords_of: HashMap<(u16, u8), HashSet<Chord>> = HashMap::new();
    for segment in &segments {
        chords_of.entry(options_key(segment)).or_default().insert(segment.chord);
    }
    let in_options = |s: &ChordSegment| chords_of[&options_key(s)].len() > 1;
    let now = slices[index].start;
    let mut parts = Vec::new();
    for kind in KINDS {
        let of_kind: Vec<usize> = (0..held.len()).filter(|&i| kinds[i] == kind).collect();
        let chords: HashSet<_> =
            of_kind.iter().map(|&i| (segments[i].chord, segments[i].members_heard)).collect();
        let readings: HashSet<_> =
            of_kind.iter().filter_map(|&i| reading_of(&held[i].state, &segments[i])).collect();
        let options = of_kind.iter().filter(|&&i| in_options(&segments[i])).count();
        let lineages: HashSet<Lineage> =
            of_kind.iter().map(|&i| (segments[i].chord, segments[i].start)).collect();
        let ages: Vec<f64> = lineages.iter().map(|&(_, start)| now - slices[start as usize].start).collect();
        let mean = ages.iter().sum::<f64>() / ages.len().max(1) as f64;
        parts.push(format!(
            "{kind:?}={}/{}/{}/{}/{mean:.1}",
            of_kind.len(),
            chords.len(),
            readings.len(),
            options
        ));
    }
    let option_groups = chords_of.values().filter(|chords| chords.len() > 1).count();
    let option_chords: usize = chords_of.values().filter(|chords| chords.len() > 1).map(HashSet::len).sum();
    let all_chords: HashSet<_> = segments.iter().map(|s| (s.chord, s.members_heard)).collect();
    let ended = MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if memo.piece != piece || index == 0 {
            *memo = Memo { piece, ..Memo::default() };
        }
        let now_held: HashMap<Lineage, ChordKind> =
            segments.iter().zip(&kinds).map(|(s, &k)| ((s.chord, s.start), k)).collect();
        let mut ended: HashMap<String, usize> = HashMap::new();
        for (lineage, kind) in &memo.held {
            if now_held.contains_key(lineage) {
                continue;
            }
            let reasons = memo.ruled.get(lineage);
            let reason = match reasons {
                Some(set) => {
                    let mut names: Vec<_> = set.iter().map(|r| short(*r)).collect();
                    names.sort();
                    names.dedup();
                    names.join("+")
                }
                None => "other".to_string(),
            };
            *ended.entry(format!("{kind:?}:{reason}")).or_default() += 1;
        }
        memo.held = now_held;
        let mut ended: Vec<_> = ended.into_iter().map(|(k, n)| format!("{k}:{n}")).collect();
        ended.sort();
        ended.join(",")
    });
    eprintln!(
        "chords piece={piece:x} slice={index} at={now} held={} chords={} option_groups={option_groups} \
         option_chords={option_chords} {} ended={ended}",
        held.len(),
        all_chords.len(),
        parts.join(" "),
    );
    if std::env::var("HARMO_LISTENER_CHORDS").is_ok_and(|v| v == "2") {
        print_chords(slices, index, &segments, &kinds);
    }
}

/// Prints the slice's notes and each chord held, with its members heard, where it began and its kind.
fn print_chords(slices: &[Slice], index: usize, segments: &[ChordSegment], kinds: &[ChordKind]) {
    use crate::pitch::tpc_name;
    let notes: Vec<String> = slices[index]
        .notes
        .iter()
        .map(|n| format!("{}{}{}", tpc_name(n.tpc), n.midi / 12 - 1, if n.attacked { "" } else { "~" }))
        .collect();
    eprintln!("  notes {}", notes.join(" "));
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (segment, kind) in segments.iter().zip(kinds) {
        let line = format!(
            "{}{:?} heard={:04b} bass={} from={} {kind:?}",
            tpc_name(segment.chord.root),
            segment.chord.quality,
            segment.members_heard,
            tpc_name(segment.bass_tpc()),
            segment.start
        );
        *counts.entry(line).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort();
    for (line, n) in counts {
        eprintln!("  {line} x{n}");
    }
}

fn short(ruled: Ruled) -> &'static str {
    match ruled {
        Ruled::Unstated(Missing::Altered) => "altered",
        Ruled::Unstated(_) => "unstated",
        Ruled::NoKind => "nokind",
        Ruled::UnansweredAnticipation => "anticipation",
        Ruled::ChangeByLeap => "leap",
        Ruled::ChangeNotReturned => "notreturned",
    }
}
