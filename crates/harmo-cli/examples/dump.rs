// dump --list FILE --to OUT: the slices of each piece, its labels, and every cadence and phrase ending offered, with the ways that hear each.
use harmo::{engine::search::analyze, heard::Heard, offers::offered::closure::hear_offered, readers::cadence::judgment::Role};
use harmo_cli::{args::Args, probe::{Setup, setup}};
use rayon::prelude::*;
use std::{collections::{BTreeMap, HashSet}, io::Write, sync::Mutex};
fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let Setup { pieces, rules, config } = setup(&args, "tune", harmo::rules::default_rules()).unwrap();
    let list = std::fs::read_to_string(args.value("list").unwrap()).unwrap();
    let wanted: HashSet<&str> = list.lines().collect();
    let out = Mutex::new(std::fs::File::create(args.value("to").unwrap()).unwrap());
    pieces.par_iter().filter(|p| wanted.contains(p.id.as_str())).for_each(|p| {
        let slices = &p.slices;
        let analysis = analyze(slices, &rules, &config.offers.engine);
        let hearings = hear_offered(Heard::moments(&analysis, slices, config.offers.settled_lag).map(|h| h.with_bars(&p.measures)), &config.offers);
        let mut offers = Vec::new();
        for (at, hs) in hearings.iter().enumerate() {
            let heard = Heard::at(&analysis, slices, at, config.offers.settled_lag);
            let mut found: BTreeMap<(&str, String), Vec<usize>> = BTreeMap::new();
            for (i, h) in hs.iter().enumerate() { for c in h.cadences_now() { found.entry((c.kind.abbreviation(), c.key.name())).or_default().push(i); } }
            let readings: Vec<_> = hs.iter().map(|h| (h.label.key.name(), h.label.figure(), h.label.chord().root)).collect();
            for ((kind, key), by) in found {
                let mut ways: BTreeMap<(usize, String, String, bool), Vec<String>> = BTreeMap::new();
                for &i in &by { for (g, d, l, j) in &hs[i].tally {
                    let hears = j.as_ref().is_some_and(|j| j.kind.abbreviation() == kind && j.key.name() == key);
                    let play = heard.keys_in_play(*g).map(|k| format!("{}{}{}|{}", if k.play.opening { "?" } else { "" }, k.play.established.name(), if k.play.cadence_open { "!" } else { "" }, k.play.locals.keys().map(|k| k.name()).collect::<Vec<_>>().join(","))).unwrap_or_default();
                    let v = ways.entry((*d, l.key.name(), l.figure(), hears)).or_default(); if !v.contains(&play) { v.push(play); }
                } }
                let j = hs[by[0]].cadences.iter().find(|j| j.kind.abbreviation() == kind && j.key.name() == key).unwrap();
                let chords: Vec<_> = j.chords.iter().map(|c| (format!("{:?}", c.role), c.segment.heard.start, c.segment.heard.duration, c.segment.label().key.name(), c.segment.label().figure(), c.segment.heard.chord.root)).collect();
                let ways: Vec<_> = ways.into_iter().filter(|((_, _, _, h), _)| *h || kind != "HC").map(|((d, k, f, h), v)| (d, k, f, h, v)).collect();
                offers.push(serde_json::json!({"at": at, "kind": kind, "key": key, "by": by, "readings": readings, "ways": ways, "chords": chords}));
            }
        }
        let ends: Vec<_> = hearings.iter().enumerate().filter(|(_, h)| h.iter().any(|h| h.ends_phrase)).map(|(at, h)| (at, h.iter().filter(|h| h.ends_phrase).count(), h.len())).collect();
        let labels: Vec<_> = p.cadence_labels.iter().flat_map(|c| &c.labels).map(|l| (l.time, l.kind.map(|k| k.abbreviation()), l.key.map(|k| k.name()))).collect();
        let sl: Vec<_> = slices.iter().enumerate().map(|(i, s)| serde_json::json!([s.start, s.duration, s.measure, s.metric_level, s.phrase, harmo::rules::key::group_boundary::begins_group(slices, i), s.notes.iter().map(|n| (n.midi, n.tpc, n.attacked as u8, n.part, n.voice, n.melody as u8)).collect::<Vec<_>>()])).collect();
        let expert: Vec<Option<String>> = slices.iter().map(|s| { let f = ((s.start + 1e-6) / 0.125).ceil() as usize; p.analyses.first().and_then(|(_, l)| l.get(f).copied().flatten()).map(|l| format!("{} {}", l.key.name(), l.figure())) }).collect();
        let line = serde_json::json!({"piece": p.id, "sets": p.sets, "labelled": p.cadence_labels.is_some(), "labels": labels, "phrase_ends": p.phrase_ends, "offers": offers, "ends": ends, "slices": sl, "expert": expert});
        writeln!(out.lock().unwrap(), "{line}").unwrap();
    });
}
