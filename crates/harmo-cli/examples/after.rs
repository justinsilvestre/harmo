// after --to FILE --modes 0,1,2 [--point end|settled] [--step N --from K]: analyses each labelled piece once, counts what is offered in each mode.
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::offered::closure::hear_offered;
use harmo_bench::cadence::offered::{count_offered, distinct_cadences};
use harmo_cli::{
    args::Args,
    probe::{Setup, setup},
};
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let Setup { pieces, rules, config } = setup(&args, "tune", harmo::rules::default_rules()).unwrap();
    let step: usize = args.value("step").map_or(1, |v| v.parse().unwrap());
    let from: usize = args.value("from").map_or(0, |v| v.parse().unwrap());
    let threads: usize = args.value("threads").map_or(4, |v| v.parse().unwrap());
    let modes: Vec<u32> = args.value("modes").unwrap().split(',').map(|v| v.parse().unwrap()).collect();
    let is_end = args.value("point").unwrap_or("end") == "end";
    let out = Mutex::new(std::fs::File::create(args.value("to").unwrap()).unwrap());
    let mut labelled: Vec<_> =
        pieces.iter().filter(|p| p.cadence_labels.is_some()).skip(from).step_by(step).collect();
    labelled.sort_by_key(|p| std::cmp::Reverse(p.slices.len()));
    let mut lines: Vec<String> = Vec::new();
    // The mode is global, so pieces go one mode at a time, in batches whose analyses are kept.
    for batch in labelled.chunks(threads) {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let analyses: Vec<std::sync::OnceLock<_>> =
            batch.iter().map(|_| std::sync::OnceLock::new()).collect();
        let each = |work: &(dyn Fn(usize) + Sync)| {
            next.store(0, Ordering::SeqCst);
            std::thread::scope(|s| {
                for _ in 0..threads {
                    s.spawn(|| {
                        loop {
                            let i = next.fetch_add(1, Ordering::SeqCst);
                            if i >= batch.len() {
                                break;
                            }
                            work(i);
                        }
                    });
                }
            });
        };
        each(&|i| {
            let _ = analyses[i].set(analyze(&batch[i].slices, &rules, &config.offers.engine));
        });
        for &mode in &modes {
            let rows = Mutex::new(Vec::new());
            each(&|i| {
                let (piece, analysis) = (batch[i], analyses[i].get().unwrap());
                let slices = &piece.slices;
                let begun = std::time::Instant::now();
                let lag = if is_end { f64::INFINITY } else { config.offers.settled_lag };
                let moments = Heard::moments(analysis, slices, lag);
                let hearings = hear_offered(moments.map(|h| h.with_bars(&piece.measures)), &config.offers);
                let secs = begun.elapsed().as_secs_f64();
                let counts = count_offered(
                    &hearings,
                    slices,
                    piece.cadence_labels.as_ref(),
                    piece.phrase_ends.as_deref(),
                );
                let offers: Vec<_> = hearings
                    .iter()
                    .enumerate()
                    .flat_map(|(at, h)| distinct_cadences(h).into_iter().map(move |c| (at, c)))
                    .map(|(at, c)| {
                        (slices[at].start, slices[at].measure, c.kind.abbreviation(), c.key.name())
                    })
                    .collect();
                let ends: Vec<f64> = hearings
                    .iter()
                    .enumerate()
                    .filter(|(_, h)| h.iter().any(|h| h.ends_phrase))
                    .map(|(at, _)| slices[at].start)
                    .collect();
                let labels: Vec<_> = piece
                    .cadence_labels
                    .iter()
                    .flat_map(|c| &c.labels)
                    .map(|l| (l.time, l.kind.map(|k| k.abbreviation()), l.key.map(|k| k.name())))
                    .collect();
                rows.lock().unwrap().push(serde_json::json!({"piece": piece.id, "sets": piece.sets, "mode": mode, "secs": secs,
                    "counts": serde_json::to_value(counts).unwrap(), "offers": offers, "ends": ends, "labels": labels}).to_string());
            });
            lines.extend(rows.into_inner().unwrap());
        }
        let mut file = out.lock().unwrap();
        for line in lines.drain(..) {
            writeln!(file, "{line}").unwrap();
        }
    }
}
