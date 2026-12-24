// around --at FILE (piece\ttime\tnote): prints the music around each, with the expert's labels.
use harmo_cli::{
    args::Args,
    probe::{Setup, setup},
};
fn name(t: i32) -> String {
    let n = ["F", "C", "G", "D", "A", "E", "B"];
    let k = t + 1;
    let a = k.div_euclid(7);
    format!(
        "{}{}",
        n[k.rem_euclid(7) as usize],
        if a >= 0 { "#".repeat(a as usize) } else { "b".repeat(-a as usize) }
    )
}
fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let Setup { pieces, .. } = setup(&args, "tune", harmo::rules::default_rules()).unwrap();
    let back: f64 = args.value("back").map_or(4.0, |v| v.parse().unwrap());
    let ahead: f64 = args.value("ahead").map_or(6.0, |v| v.parse().unwrap());
    for line in std::fs::read_to_string(args.value("at").unwrap()).unwrap().lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let p = pieces.iter().find(|p| p.id == f[0]).unwrap();
        let t: f64 = f[1].parse().unwrap();
        println!("\n### {} {}", f[0], f[2..].join(" "));
        let mut last = String::new();
        for s in p.slices.iter().filter(|s| s.start >= t - back - 1e-6 && s.start <= t + ahead) {
            let mut n: Vec<_> = s.notes.iter().collect();
            n.sort_by_key(|n| n.midi);
            let txt: Vec<String> = n
                .iter()
                .map(|n| format!("{}{}{}", if n.attacked { "" } else { "_" }, name(n.tpc), n.midi / 12 - 1))
                .collect();
            let label = p.analyses[0]
                .1
                .get((s.start * 8.0).round() as usize)
                .copied()
                .flatten()
                .map_or("-".into(), |l| format!("{} {}", l.key.name(), l.figure()));
            let shown = if label == last { "".into() } else { label.clone() };
            last = label;
            let cad: Vec<String> = p
                .cadence_labels
                .iter()
                .flat_map(|c| &c.labels)
                .filter(|l| (l.time - s.start).abs() < 0.01)
                .map(|l| l.kind.map_or("PHRASE-END".into(), |k| k.abbreviation().to_string()))
                .collect();
            println!(
                "{} m{:<3} {:7.2} L{} {:<42} {:<18} {}",
                if (s.start - t).abs() < 1e-6 { ">" } else { " " },
                s.measure,
                s.start,
                s.metric_level,
                txt.join(" "),
                shown,
                cad.join(",")
            );
        }
    }
}
