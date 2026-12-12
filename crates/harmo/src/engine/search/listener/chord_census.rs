//! A count of why the states held after each slice hold the chords they do, printed with `HARMO_LISTENER_CHORDS`
//! set. Each state's chord is classed by what keeps it (`ChordKind`), and, apart from that, by whether another
//! chord held over the same bass has the same members heard, so that the two are options of one unsettled
//! reading. For each kind it counts the states, the chords and the readings, how long the chords have been
//! held, and which event ended the chords that left play at the slice.
//!
//! It is for diagnosis, and reads the search without changing it.

use super::chord_kind::{ChordKind, kind_of, options_key};
use super::merge::Held;
use super::reading::reading_of;
use crate::engine::model::ChordSegment;
use crate::engine::moment::Moment;
use crate::engine::search::pending::Pending;
use crate::rules::chord::condition::Ruled;
use crate::rules::chord::condition::stated::Missing;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

const KINDS: [ChordKind; 5] =
    [ChordKind::Kept, ChordKind::Implied, ChordKind::Stated, ChordKind::Entered, ChordKind::Carried];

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
    report_carried(slices, index, &segments, &kinds);
}

/// Prints, for the states holding a chord carried at the slice, what keeps it: whether the notes state no chord
/// there, the notes outside it sounding, by how their lines class them (or as struck before and held, or not yet
/// shown), and whether the notes within a quarter note of the slice state another chord outright.
fn report_carried(slices: &[Slice], index: usize, segments: &[ChordSegment], kinds: &[ChordKind]) {
    use crate::rules::chord::condition::change::{sounds_another_chord, states_another_chord};
    use crate::rules::chord::contradiction::states_no_chord;
    use crate::rules::chord::nonchord_tone::NoteLine;
    let carried: Vec<&ChordSegment> =
        segments.iter().zip(kinds).filter(|(_, k)| **k == ChordKind::Carried).map(|(s, _)| s).collect();
    if carried.is_empty() {
        return;
    }
    let at = slices[index].start;
    let near = slices.iter().filter(|s| s.start < at + 1.0 && s.start + s.duration > at - 1.0);
    let union = near.flat_map(|s| s.notes.iter()).fold(0u16, |set, n| set | 1 << n.midi.rem_euclid(12));
    let line = states_no_chord(slices, index);
    let mut counts: HashMap<String, usize> = HashMap::new();
    let slice = &slices[index];
    for segment in &carried {
        let chord = segment.chord;
        let members = chord.members().fold(0u16, |set, tpc| set | 1 << crate::pitch::pitch_class(tpc));
        let outlines = crate::score::thin_texture::states_chord(union) && union & !members != 0;
        *counts.entry(format!("outlines_other={outlines}")).or_default() += 1;
        let why = match (segment.listening.change.is_some(), states_another_chord(slice, chord)) {
            (true, _) => "change_in_play",
            (false, true) => "states_other_now",
            _ if sounds_another_chord(slice, chord) => "other_held_not_struck",
            _ if outlines => "outlined_over_time",
            _ => "no_other_chord",
        };
        *counts.entry(format!("why:{why}")).or_default() += 1;
        *counts.entry(format!("pending={}", segment.listening.unresolved().count())).or_default() += 1;
        for note in slices[index].notes.iter().filter(|n| chord.member_index_enharmonic(n.tpc).is_none()) {
            let name = match note.attacked {
                false => "held".to_string(),
                true => {
                    let kind = NoteLine::of(slices, index, note).kind(false, false);
                    kind.map_or("nokind".to_string(), |k| format!("{k:?}"))
                }
            };
            *counts.entry(format!("note:{name}")).or_default() += 1;
        }
    }
    let mut counts: Vec<_> = counts.into_iter().map(|(k, n)| format!("{k}:{n}")).collect();
    counts.sort();
    eprintln!("carried slice={index} line={line} states={} {}", carried.len(), counts.join(" "));
    if std::env::var_os("HARMO_CARRIED_EXAMPLES").is_some() {
        use crate::pitch::tpc_name;
        let mut seen = HashSet::new();
        for segment in &carried {
            if !seen.insert((segment.chord, segment.start)) {
                continue;
            }
            let start = segment.start as usize;
            let from = start.max(index.saturating_sub(12));
            let notes: Vec<String> = (from..=index)
                .map(|i| {
                    let n: Vec<String> = slices[i]
                        .notes
                        .iter()
                        .map(|n| {
                            let out = if segment.chord.member_index_enharmonic(n.tpc).is_none() { "*" } else { "" };
                            format!("{}{}{}{}", tpc_name(n.tpc), n.midi / 12 - 1, if n.attacked { "" } else { "~" }, out)
                        })
                        .collect();
                    format!("[{}]", n.join(" "))
                })
                .collect();
            eprintln!(
                "example slice={index} m={} chord={}{:?} start={start} age={} pending={} {}",
                slices[index].measure,
                tpc_name(segment.chord.root),
                segment.chord.quality,
                index - start,
                segment.listening.unresolved().count(),
                notes.join(" ")
            );
        }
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
