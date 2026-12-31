//! A probe of the readings from home that harmo says beside its readings (`readers::key_beneath`): at each slice of a stretch heard
//! within a home key, the chord ranked first named in that key, whether it is offered, what stopped it, and the bench's verdict
//! on it beside those on the readings offered, once the piece has been heard.

use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::layer::ChordName;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::{chosen_at, offered_at, offered_given_at};
use harmo::offers::order::Moment;
use harmo::offers::order::cost::{costs, margin};
use harmo::readers::key_beneath::{Visit, visits};
use harmo::rules::key::opening::{has_as_degree, tonic_triad};
use harmo::theory::chord::Quality;
use harmo::theory::diatonic::is_diatonic;
use harmo::theory::label::Label;
use harmo_bench::compare_runs::position::place_of;
use harmo_bench::offered::contexts::{HeldPaths, Offer, first_frames};
use harmo_bench::offered::ways::Kept;
use harmo_bench::practical::key::Judged;
use harmo_bench::practical::tally::PieceExperts;
use harmo_bench::runner::{BenchPiece, EvalConfig};
use rayon::prelude::*;
use serde_json::{Value, json};

pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<Value> {
    pieces.par_iter().flat_map_iter(|piece| piece_named(piece, rules, config)).collect()
}

/// The chord named from home, and how: `tonic` of the key visited or of home, `applied` to a degree, `plain` as a chord of the home
/// key's scale, or none where the readings have no such name.
fn from_home(visit: &Visit, chord: &Label) -> (Option<Label>, &'static str) {
    let plain = Label::new(visit.home, None, chord.chord(), chord.bass());
    let read_in = chord.reference_key();
    let above = chord.root - read_in.tonic;
    let is_fifth = above == 1 && matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let leading = [Quality::Diminished, Quality::DiminishedSeventh, Quality::HalfDiminishedSeventh];
    let is_dominant = is_fifth || (above == 5 && leading.contains(&chord.quality));
    match () {
        _ if read_in == visit.home || chord.chord() == tonic_triad(visit.home) => (Some(plain), "home"),
        _ if chord.chord() == tonic_triad(visit.key) => (Some(plain), "tonic"),
        _ if is_dominant && has_as_degree(visit.home, read_in) => {
            (Some(Label::new(visit.home, Some(read_in), chord.chord(), chord.bass())), "applied")
        }
        _ if is_diatonic(chord.chord(), visit.home) => (Some(plain), "plain"),
        _ => (None, "none"),
    }
}

fn piece_named(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<Value> {
    let config = &config.judged();
    let slices = &piece.slices;
    let analysis = analyze(slices, rules, &config.offers.engine);
    let mut settled = config.offers.clone();
    settled.offer_lag = settled.settled_lag;
    let mut line: Vec<(usize, usize, Label)> = Vec::new();
    for at in 0..slices.len() {
        let Some(&first) = offered_at(&analysis, slices, at, &settled).first() else { continue };
        match line.last_mut().filter(|last| last.1 == at && last.2 == first) {
            Some(last) => last.1 = at + 1,
            None => line.push((at, at + 1, first)),
        }
    }
    let chords: Vec<Label> = line.iter().map(|l| l.2).collect();
    let visits = visits(&chords);
    let count = piece.analyses[0].1.len();
    let frames = first_frames(slices, count);
    let experts = PieceExperts::new(piece, config);
    let mut kept = Kept::default();
    let mut rows = Vec::new();
    for (index, visit) in visits.iter().enumerate() {
        let mut renamed: Vec<Option<Label>> = vec![None; count];
        for (place, &(from, to, label)) in line.iter().enumerate() {
            let within = (visit.first..=visit.last).contains(&place);
            let label = if within { from_home(visit, &label).0.unwrap_or(label) } else { label };
            renamed[frames[from]..frames[to]].fill(Some(label));
        }
        let as_line = experts.sequence_verdicts(&renamed);
        for &(from, to, chord) in &line[visit.first..=visit.last] {
            let (name, class) = from_home(visit, &chord);
            for at in from..to {
                let labelled = (frames[at]..frames[at + 1]).filter(|&f| experts.is_labelled(f)).count();
                if labelled == 0 {
                    continue;
                }
                let frame = frames[at];
                let heard = Heard::at(&analysis, slices, at, config.offers.offer_lag);
                let given = offered_given_at(&analysis, slices, at, &config.offers);
                let labels: Vec<Label> = given.iter().map(|(given, _)| given.label()).collect();
                let pool = OfferPool::for_offers(&heard, &config.offers);
                let mut paths = HeldPaths::new(heard, pool.as_deref(), &frames, (piece, config, &mut kept));
                let mut offers: Vec<Offer> =
                    given.iter().map(|(given, _)| paths.offer(&given.givers(), given.label())).collect();
                let same = |label: &Label| ChordName::of(label) == ChordName::of(&chord);
                let holder = given.iter().find(|(given, _)| same(&given.label()));
                let mut dearer = None;
                if let Some(name) = name {
                    let givers = holder.map(|(given, _)| given.givers()).unwrap_or_default();
                    offers.push(paths.offer(&givers, name));
                    let mut all = labels.clone();
                    all.push(name);
                    let costs = costs(&Moment::of(&heard, &config.offers), &all);
                    let least = costs.iter().map(|c| c.total()).fold(f64::INFINITY, f64::min);
                    let cost = costs.last().unwrap();
                    dearer = Some((cost.total() - least, cost.key.amount));
                }
                let verdicts =
                    experts.offered_verdicts_as((frame, &[offers]), &|_, _| Judged::Alone).remove(0);
                let good = |kind: harmo_bench::practical::kind::Kind| kind.category().is_acceptable();
                let written: Vec<Label> =
                    piece.analyses.iter().filter_map(|(_, l)| l.get(frame).copied().flatten()).collect();
                rows.push(json!({
                    "piece": piece.id, "place": place_of(&piece.measures, frame), "frame": frame, "frames": labelled,
                    "visit": index, "home": visit.home.name(), "key": visit.key.name(), "by": visit.shown_by,
                    "class": class, "name": name.map(|n| n.figure()), "chord": format!("{}: {}", chord.key.name(), chord.figure()),
                    "offered": name.is_some_and(|name| labels.contains(&name)),
                    "chosen": name.is_some_and(|name| chosen_at(&analysis, slices, at, &config.offers).contains(&name)),
                    "same_chord": holder.is_some(),
                    "good": name.and_then(|_| verdicts.last()).map(|v| good(v.kind)),
                    "good_as_line": as_line[frame].map(|v| good(v.kind)),
                    "good_key": name.and_then(|_| verdicts.last()).map(|v| v.key.is_acceptable()),
                    "others_good": verdicts[..labels.len().min(verdicts.len())].iter().filter(|v| good(v.kind)).count(),
                    "others": labels.len(),
                    "written": name.is_some_and(|name| written.contains(&name)),
                    "expert_keys": written.iter().map(|l| l.key.name()).collect::<Vec<_>>(),
                    "experts": written.iter().map(|l| l.figure()).collect::<Vec<_>>(),
                    "visited_written": written.contains(&chord),
                    "dearer": dearer.map(|d| d.0), "key_cost": dearer.map(|d| d.1), "margin": margin(),
                    "thin": piece.thin.get(frame),
                }));
            }
        }
    }
    rows
}
