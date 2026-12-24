// miss --modes M --step --from: for each PAC/IAC label in key K, why no reading offered hears it: readings offered of the tonic in root position, whether the chord opens there, and what rejects it.
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::offered::closure::hear_offered;
use harmo::readers::cadence::hearing::hearing_at;
use harmo_cli::{
    args::Args,
    probe::{Setup, setup},
};
use rayon::prelude::*;
fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let Setup { pieces, rules, config } = setup(&args, "tune", harmo::rules::default_rules()).unwrap();
    let step: usize = args.value("step").map_or(1, |v| v.parse().unwrap());
    let from: usize = args.value("from").map_or(0, |v| v.parse().unwrap());
    let labelled: Vec<_> =
        pieces.iter().filter(|p| p.cadence_labels.is_some()).skip(from).step_by(step).collect();
    labelled.into_par_iter().for_each(|piece| {
        let slices = &piece.slices;
        let labels: Vec<_> = piece
            .cadence_labels
            .iter()
            .flat_map(|c| &c.labels)
            .filter(|l| {
                l.kind.is_some_and(|k| ["PAC", "IAC", "HC"].contains(&k.abbreviation())) && l.key.is_some()
            })
            .collect();
        if labels.is_empty() {
            return;
        }
        let analysis = analyze(slices, &rules, &config.offers.engine);
        for l in labels {
            let (kind, key) = (l.kind.unwrap(), l.key.unwrap());
            let near: Vec<usize> =
                (0..slices.len()).filter(|&i| (slices[i].start - l.time).abs() <= 1.0 + 1e-6).collect();
            let mut why: Vec<(u8, String)> = vec![];
            for &at in &near {
                let heard =
                    Heard::through(&analysis, slices, at, slices.len() - 1).with_bars(&piece.measures);
                let hearings = hear_offered(std::iter::once(heard), &config.offers).remove(0);
                if hearings.iter().any(|h| h.cadences_now().any(|c| c.kind == kind)) {
                    why.push((9, "offered".into()));
                    break;
                }
                let root = if kind.abbreviation() == "HC" { key.tonic + 1 } else { key.tonic };
                for h in &hearings {
                    if h.label.key.tonic != key.tonic || h.label.root != root || h.label.inversion != 0 {
                        continue;
                    }
                    let seg = heard.segment_covering(h.hypothesis, at).unwrap();
                    if seg.slices.0 != at {
                        why.push((1, "chord began before".into()));
                        continue;
                    }
                    match hearing_at(&heard, h.hypothesis, config.offers.offer_lag) {
                        Ok(j) => why.push((4, format!("heard {}", j.kind.abbreviation()))),
                        Err(f) => why.push((
                            3,
                            format!(
                                "{}: {}",
                                f.rule,
                                f.found.split(":").last().unwrap_or("").chars().take(60).collect::<String>()
                            ),
                        )),
                    }
                }
            }
            let best = why
                .into_iter()
                .max()
                .unwrap_or((0, "tonic (or V) not offered in the key in root position".into()));
            println!("{}\t{}\t{}\t{}\t{}", kind.abbreviation(), best.1, piece.id, l.time, key.name());
        }
    });
}
