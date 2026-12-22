//! For diagnosis only: which allowances of the chord conditions (`rules::chord::condition`) the chord of a reading
//! was heard through, from the slice where it began up to the report point or its end there, found by hearing its
//! slices again with the conditions recording (`condition::record`). The offer-sources trace writes them where
//! `HARMO_OFFER_CLASSES` is set. Nothing here is read by the search.

use crate::engine::chord::hooks::{ChordSliceContext, members_sounding};
use crate::engine::chord::listening::ChordListening;
use crate::engine::model::KeyHypothesisId;
use crate::engine::ruleset::RuleSet;
use crate::heard::Heard;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::hear;
use crate::rules::chord::condition::record::{self, Event, Resolved, Why};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use std::collections::BTreeMap;

/// The fields written when the reading has no segment.
const NONE: &str = "-\t-\t-\t-\t-\t-\t-\t-\t-";

/// Returns, tab-separated, for the chord that a holder gives the moment heard: the rules that propose it where it
/// began; each note outside it judged while it went on, by the kind it was last given, with `.bass` where it is the
/// slice's lowest note, `.strong` where struck at a metric level of 3 or more, and `.first` where it sounds at the
/// chord's first slice, with counts; each change in play (decision 9) by how its bass came, with counts; whether the
/// chord ended before the report point with a change still in play (`1`); the slices where the notes sound a whole
/// triad other than the chord with no change in play, by why, with counts; whether hearing the slices again gave
/// what the search held (`ok`, `diff`, or `ruled@SLICE:WHY`); the chord's first and last slice heard, with
/// `ended` where it ended before the report point; whether the opening reading is unsettled (`1`) or not (`0`)
/// where the holder heard the moment and at the report point (`opening`); and what lets the chord stand at the
/// moment heard (`at_moment`).
pub fn allowances(heard: &Heard, holder: KeyHypothesisId, rules: &RuleSet) -> String {
    let now = heard.now();
    let Some(segment) = heard.segment_at(holder, now) else { return NONE.to_string() };
    let segment = segment.heard;
    let (start, chord, slices) = (segment.start as usize, segment.chord, heard.slices());
    let own = |id: KeyHypothesisId| {
        let s = heard.segment(id).heard;
        s.start == segment.start && s.chord == chord
    };
    let Some(last_of) = heard.path_back(holder).find(|&id| own(id)) else { return NONE.to_string() };
    let end = heard.slice_of(last_of).min(heard.last());
    let ended = end < heard.last();
    let (heard_again, events) = record::recording(|| {
        let mut before = ChordListening::default();
        let mut members = 0u8;
        let mut each = Vec::with_capacity(end + 1 - start);
        for index in start..=end {
            members |= members_sounding(chord, &slices[index]);
            let mut context =
                ChordSliceContext::at(slices, index, chord, index == start).over(segment.held_bass);
            context.members_heard = members;
            match hear(&context.from(start), before) {
                Ok(listening) => {
                    each.push(listening);
                    before = listening;
                }
                Err(ruled) => return Err((index, ruled)),
            }
        }
        Ok(each)
    });
    let proposers = rules.chord.proposers_of(slices, start, chord);
    let proposers = if proposers.is_empty() { "-".to_string() } else { proposers.join("+") };
    let span = format!("{start}:{end}{}", if ended { ":ended" } else { "" });
    let span = format!("{span}\t{}", opening(heard, holder));
    let each = match heard_again {
        Ok(each) => each,
        Err((index, ruled)) => {
            let at = at_moment(heard, (start, chord), &[], &events);
            return format!(
                "{proposers}\t-\t-\t-\t-\truled@{index}:{}\t{span}\t{at}",
                ruled.name().replace(' ', "_")
            );
        }
    };
    let stored = heard.segment(last_of).heard.listening;
    let check = if each.last() == Some(&stored) { "ok" } else { "diff" };
    let unsettled = ended && each.last().is_some_and(|l| l.change.is_some());
    format!(
        "{proposers}\t{}\t{}\t{}\t{}\t{check}\t{span}\t{}",
        counted(notes(slices, start, &events)),
        counted(changes(heard, start, &each, &events)),
        u8::from(unsettled),
        counted(triads(slices, start, chord, &each)),
        at_moment(heard, (start, chord), &each, &events),
    )
}

/// What lets the chord stand at the moment heard, `;`-separated: each note sounding there outside the chord, by the
/// kind it was last given (`unjudged` where none was recorded), with `.bass`, `.strong` (struck at a metric level of 3
/// or more), `.struck` (struck at the moment) and `.first` (struck at the chord's first slice), then `:` and how its
/// line comes to it and leaves it (`S` the same pitch, `s` a step, `L` a leap, `R` silence, `?` not yet known); the
/// change in play there, by how its bass came (`changes`), or `-`; and the whole triad other than the chord the
/// notes sound there with no change in play, by why no change came (`triads`), or `-`.
fn at_moment(
    heard: &Heard,
    (start, chord): (usize, Chord),
    each: &[ChordListening],
    events: &[Event],
) -> String {
    use crate::score::lines::{Adjacent, next_in_line, onset_index, previous_in_line};
    let (slices, now) = (heard.slices(), heard.now());
    let slice = &slices[now];
    let step = |from: i32, to: i32| match (to - from).abs() {
        0 => 'S',
        1 | 2 => 's',
        _ => 'L',
    };
    let mut tokens = Vec::new();
    for note in slice.notes.iter().filter(|n| chord.member_index_enharmonic(n.tpc).is_none()) {
        let onset = onset_index(slices, now, note);
        let why = events.iter().rev().find_map(|e| match *e {
            Event::Note { onset: o, midi, line, why, .. }
                if o == onset && midi == note.midi && line == (note.part, note.voice) =>
            {
                Some(why)
            }
            _ => None,
        });
        let name = why.map_or("unjudged".to_string(), why_name);
        let bass = if slice
            .bass()
            .is_some_and(|b| b.midi == note.midi && (b.part, b.voice) == (note.part, note.voice))
        {
            ".bass"
        } else {
            ""
        };
        let strong = if slices[onset].metric_level >= 3 { ".strong" } else { "" };
        let struck = if onset == now { ".struck" } else { "" };
        let first = if onset == start { ".first" } else { "" };
        let into = match previous_in_line(slices, now, note) {
            Adjacent::Note { slice: s, index } => step(slices[s].notes[index].midi, note.midi),
            Adjacent::Silence => 'R',
            Adjacent::Beyond => '?',
        };
        let out =
            match next_in_line(slices, now, note, slices[heard.last()].start + slices[heard.last()].duration)
            {
                Adjacent::Note { slice: s, index } => step(note.midi, slices[s].notes[index].midi),
                Adjacent::Silence => 'R',
                Adjacent::Beyond => '?',
            };
        tokens.push(format!("{name}{bass}{strong}{struck}{first}:{into}{out}"));
    }
    let notes = if tokens.is_empty() { "-".to_string() } else { tokens.join(",") };
    let offset = now.checked_sub(start).filter(|&o| o < each.len());
    let change = match offset.and_then(|o| each[o].change.map(|_| o)) {
        Some(mut o) => {
            while o > 0 && each[o - 1].change.is_some() {
                o -= 1;
            }
            changes(heard, start, &each[..=o], events).pop().unwrap_or_else(|| "-".to_string())
        }
        None => "-".to_string(),
    };
    let triad = match offset {
        Some(o) if each[o].change.is_none() => triad_reason(slice, chord).unwrap_or("-"),
        _ => "-",
    };
    format!("{notes};{change};{triad}")
}

/// Whether the opening reading is unsettled where the holder heard the moment, then at the report point: `1`, `0`,
/// or `-` where the keys in play are not known.
fn opening(heard: &Heard, holder: KeyHypothesisId) -> String {
    let limit = heard.first_stored_after(heard.now());
    let mut at_moment = holder;
    while at_moment != KeyHypothesisId::NONE && at_moment.0 >= limit {
        at_moment = heard.parent_of(at_moment);
    }
    let open = |id: KeyHypothesisId| match id == KeyHypothesisId::NONE {
        true => "-",
        false => heard.keys_in_play(id).map_or("-", |keys| if keys.play.opening { "1" } else { "0" }),
    };
    format!("{}{}", open(at_moment), open(holder))
}

/// Writes tokens with their counts, `-` where there are none.
fn counted(tokens: Vec<String>) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for token in tokens {
        *counts.entry(token).or_default() += 1;
    }
    match counts.is_empty() {
        true => "-".to_string(),
        false => counts.iter().map(|(t, n)| format!("{t}:{n}")).collect::<Vec<_>>().join(","),
    }
}

/// The kind each note outside the chord was last given, one token a note.
fn notes(slices: &[Slice], start: usize, events: &[Event]) -> Vec<String> {
    let mut last: BTreeMap<(usize, i32, (u16, u16)), Why> = BTreeMap::new();
    for event in events {
        if let Event::Note { onset, midi, line, why, .. } = *event {
            last.insert((onset, midi, line), why);
        }
    }
    last.into_iter()
        .map(|((onset, midi, line), why)| {
            let slice = &slices[onset];
            let is_bass = |b: &crate::score::slicing::SliceNote| b.midi == midi && (b.part, b.voice) == line;
            let bass = if slice.bass().is_some_and(is_bass) { ".bass" } else { "" };
            let strong = if slice.metric_level >= 3 { ".strong" } else { "" };
            let first = if onset == start { ".first" } else { "" };
            format!("{}{bass}{strong}{first}", why_name(why))
        })
        .collect()
}

fn why_name(why: Why) -> String {
    let resolved = |r: Resolved| match r {
        Resolved::ToNonchord => "+to-nct",
        Resolved::LeapBack => "+leap-back",
        Resolved::Pending => "?",
        Resolved::NoKind => "+nokind",
        Resolved::Unjudged | Resolved::Member => "",
    };
    match why {
        Why::PedalBass => "pedal".to_string(),
        Why::UpperPedal => "upper-pedal".to_string(),
        Why::Kind(kind, r) => format!("{}{}", kind.name(), resolved(r)),
        Why::FreeAnticipation => "free-anticipation".to_string(),
        Why::AfterRest(r) => format!("appoggiatura-after-rest{}", resolved(r)),
        Why::LineStops => "line-stops".to_string(),
        Why::NotShown => "not-shown".to_string(),
        Why::Ninth => "ninth".to_string(),
        Why::NoKind => "nokind".to_string(),
    }
}

/// How the bass came to each change that came into play while the chord went on: `from-start` (the notes state
/// another chord at its first slice), `passing` or `neighbour` (a bass come by step that goes on by step the same
/// way, or back, by the report point), `step-open` (not yet gone on), `step-other`, `held` (not struck again),
/// `struck-pedal` (struck again at its pitch) or `rest-pedal` (struck again at its pitch after a rest in its line).
fn changes(heard: &Heard, start: usize, each: &[ChordListening], events: &[Event]) -> Vec<String> {
    let slices = heard.slices();
    let mut tokens = Vec::new();
    for (offset, listening) in each.iter().enumerate() {
        let Some(change) = listening.change else { continue };
        let index = start + offset;
        if offset > 0 && each[offset - 1].change.is_some() {
            continue;
        }
        if change.from_start {
            tokens.push("from-start".to_string());
            continue;
        }
        let approach = events.iter().rev().find_map(|e| match *e {
            Event::Approach { at, by_step, rests, before } if at == index => Some((by_step, rests, before)),
            _ => None,
        });
        let token = match approach {
            None => "held",
            Some((false, true, _)) => "rest-pedal",
            Some((false, false, _)) => "struck-pedal",
            Some((true, _, before)) => step_kind(slices, (index, heard.last()), change.bass, before),
        };
        tokens.push(token.to_string());
    }
    tokens
}

/// Whether a bass come by step from `before` to `bass` at slice `index` goes on by step the same way (`passing`)
/// or back to `before` (`neighbour`) by slice `last`.
fn step_kind(
    slices: &[Slice],
    (index, last): (usize, usize),
    bass: i32,
    before: Option<i32>,
) -> &'static str {
    let next = (index + 1..=last).filter_map(|i| slices[i].bass()).map(|b| b.midi).find(|&m| m != bass);
    match (next, before) {
        (None, _) => "step-open",
        (Some(next), Some(before)) if next == before => "neighbour",
        (Some(next), Some(before))
            if (next - bass).signum() == (bass - before).signum() && (next - bass).abs() <= 2 =>
        {
            "passing"
        }
        _ => "step-other",
    }
}

/// For each slice where the notes sound a whole triad other than the chord while no change is in play, why no
/// change came: `within-chord` (every note of the triad is a member, and it lacks the chord's root, as the upper
/// triad of a seventh chord), `seventh` (its notes outside the chord are only a seventh above its root),
/// `struck-earlier` (no note outside the chord is struck at the slice, as `change::states_another_chord` asks), or `other`. One token a slice, the reason nearest a change.
fn triads(slices: &[Slice], start: usize, chord: Chord, each: &[ChordListening]) -> Vec<String> {
    let mut tokens = Vec::new();
    for (offset, listening) in each.iter().enumerate() {
        if listening.change.is_some() {
            continue;
        }
        if let Some(why) = triad_reason(&slices[start + offset], chord) {
            tokens.push(why.to_string());
        }
    }
    tokens
}

const TRIADS: [Quality; 4] = [Quality::Major, Quality::Minor, Quality::Diminished, Quality::Augmented];

fn triad_reason(slice: &Slice, chord: Chord) -> Option<&'static str> {
    let is_member = |tpc: Tpc| chord.member_index_enharmonic(tpc).is_some();
    let is_seventh = |tpc: Tpc| [chord.root - 2, chord.root + 5].map(pitch_class).contains(&pitch_class(tpc));
    let is_outside = |tpc: Tpc| !is_member(tpc) && !is_seventh(tpc);
    let sounds = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let root_class = pitch_class(chord.root);
    let mut best: Option<(u8, &'static str)> = None;
    for root in &slice.notes {
        for quality in TRIADS {
            let members: Vec<Tpc> = quality.template().iter().map(|i| root.tpc + i).collect();
            if !members.iter().all(|&tpc| sounds(tpc)) {
                continue;
            }
            let outside: Vec<Tpc> = members.iter().copied().filter(|&tpc| is_outside(tpc)).collect();
            let why = if members.iter().all(|&tpc| is_member(tpc)) {
                if members.iter().any(|&tpc| pitch_class(tpc) == root_class) {
                    continue;
                }
                (1, "within-chord")
            } else if outside.is_empty() {
                (2, "seventh")
            } else if !slice.notes.iter().any(|n| n.attacked && is_outside(n.tpc)) {
                (3, "struck-earlier")
            } else {
                (4, "other")
            };
            if best.is_none_or(|b| why.0 > b.0) {
                best = Some(why);
            }
        }
    }
    best.map(|b| b.1)
}
