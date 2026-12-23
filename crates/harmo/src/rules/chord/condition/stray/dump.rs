//! Trial only: prints every struck note outside each reading borne out, with what the trial rules ask of it.
use super::super::{is_ninth, unresolved::is_upper_pedal};
use super::*;
use crate::heard::Heard;
use crate::rules::chord::contradiction::states_no_chord;
use crate::rules::chord::nonchord_tone::motion;
use crate::score::lines::sounds_to_end;
use crate::theory::label::Label;
use std::fmt::Write;

fn on() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("HARMO_RSD").is_some());
    *ON
}

fn code(m: Motion) -> String {
    match m {
        Motion::Same => "=".into(),
        Motion::Step(d) => format!("s{d}"),
        Motion::Leap(d) => format!("l{d}"),
        Motion::Silence => "_".into(),
        Motion::Beyond => "?".into(),
    }
}

pub fn elsewhere(slices: &[Slice], (onset, note): (usize, &SliceNote), until: f64) -> bool {
    let Some(release) = (onset + 1..slices.len()).find(|&i| !holds(&slices[i], note)) else { return false };
    let is_near = |n: &SliceNote| n.attacked && matches!(motion(note, n), Motion::Step(_) | Motion::Same);
    let mut voices = slices[release].notes.iter().filter(|n| n.part == note.part && !is_same_line(n, note));
    if voices.any(is_near) {
        return true;
    }
    let longest = (slices[release].start - slices[onset].start).max(1.0) + 1e-6;
    let is_in_reach = |s: &&Slice| s.start <= until + 1e-6 && s.start - slices[release].start <= longest;
    let struck = |s: &&Slice| s.notes.iter().any(|n| n.attacked && is_same_line(n, note));
    let next = slices[release..].iter().take_while(is_in_reach).find(struck);
    next.is_some_and(|s| s.notes.iter().any(|n| is_same_line(n, note) && is_near(n)))
}

fn notes(slices: &[Slice], chord: Chord, (start, end): (usize, usize), now: usize) -> String {
    let until = slices.last().map_or(0.0, |s| s.start + s.duration);
    let member = |n: &SliceNote| chord.member_index_enharmonic(n.tpc).is_some();
    let mut out = String::new();
    for onset in start..=now {
        for note in &slices[onset].notes {
            if !note.attacked || member(note) || is_ninth(chord, note.tpc)
                || !slices[onset + 1..=now].iter().all(|s| holds(s, note)) {
                continue;
            }
            let s = &slices[onset];
            let line = NoteLine::heard_by_listener(slices, onset, note, until);
            let next = line.next_at.map(|(i, k)| (i, slices[i].notes[k]));
            let is_bass = s.bass().is_some_and(|b| b.midi == note.midi);
            let steps = |n: Option<&SliceNote>| n.is_some_and(|n| matches!(motion(note, n), Motion::Step(_)));
            let b = |x: bool| u8::from(x);
            let held = s.notes.iter().filter(|n| !n.attacked && member(n)).count();
            let struck = s.notes.iter().filter(|n| n.attacked && member(n)).count();
            let _ = write!(out, "{}{{\"o\":{},\"m\":{},\"b\":{},\"n\":{},\"lv\":{},\"nlv\":{},\"f\":{},\"ap\":\"{}\",\"dep\":\"{}\",\"nin\":{},\"nmem\":{},\"comp\":{},\"kind\":\"{}\",\"ped\":{},\"own\":{},\"oth\":{},\"noch\":{},\"else\":{},\"held\":{},\"struck\":{},\"single\":{},\"toend\":{},\"nat\":{}}}",
                if out.is_empty() { "" } else { "," }, s.start, note.midi, b(is_bass), s.notes.len(), s.metric_level,
                next.map_or(-1, |(i, _)| i32::from(slices[i].metric_level)), b(onset == start), code(line.approach()), code(line.departure()),
                b(next.is_some_and(|(i, _)| i <= end)), b(next.is_some_and(|(_, n)| member(&n))),
                b(steps(line.following().get(1))),
                line.kind(false, false).map_or(String::from("-"), |k| format!("{k:?}")),
                b(is_upper_pedal(slices, onset, note)), b(is_own_seventh(chord, note)),
                b(is_of_other_chord(slices, chord, (onset, note))), b(states_no_chord(slices, onset)),
                b(elsewhere(slices, (onset, note), until)), held, struck, b(s.is_single_line()), b(sounds_to_end(slices, onset, note)),
                next.map_or(-1.0, |(i, _)| slices[i].start));
        }
    }
    out
}

pub fn print(heard: &Heard, readings: impl Iterator<Item = (Label, Vec<(usize, usize)>)>) {
    if !on() {
        return;
    }
    let slices = &heard.slices()[..=heard.last()];
    let (t, l) = (slices[heard.now()].start, slices[heard.last()].start - slices[heard.now()].start);
    let mut found: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (label, spans) in readings {
        let key = format!("{}|{}|{} {:?} {}", label.key.name(), label.figure(), pitch_class(label.root), label.quality, label.inversion);
        let list = found.entry(key).or_default();
        for span in spans {
            let n = format!("[{}]", notes(slices, label.chord(), span, heard.now()));
            if !list.contains(&n) { list.push(n) }
        }
    }
    let body: Vec<String> = found.iter().map(|(k, v)| format!("\"{k}\":[{}]", v.join(","))).collect();
    eprintln!("RSD {{\"t\":{t},\"l\":{l},\"r\":{{{}}}}}", body.join(","));
}
