// ways --at FILE: the ways on from each reading offered at the places listed.
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::closure::hear_offered;
use harmo::offers::offered::ways_on::ways_on;
use harmo_cli::{
    args::Args,
    probe::{Setup, setup},
};
fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let Setup { pieces, rules, config } = setup(&args, "tune", harmo::rules::default_rules()).unwrap();
    for line in std::fs::read_to_string(args.value("at").unwrap()).unwrap().lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let p = pieces.iter().find(|p| p.id == f[0]).unwrap();
        let t: f64 = f[1].parse().unwrap();
        println!("### {line}");
        let analysis = analyze(&p.slices, &rules, &config.offers.engine);
        let at = p.slices.iter().position(|s| (s.start - t).abs() < 1e-6).unwrap();
        let heard = Heard::through(&analysis, &p.slices, at, p.slices.len() - 1).with_bars(&p.measures);
        let pool = OfferPool::for_offers(&heard, &config.offers).unwrap();
        for h in &hear_offered(std::iter::once(heard), &config.offers)[0] {
            let segs: Vec<_> =
                heard.segments_of(h.hypothesis).iter().map(|s| heard.segment(s.hypothesis)).collect();
            let show = |s: &harmo::engine::model::KeySegment| {
                format!(
                    "{:.2}+{:.2} {} {}",
                    p.slices[s.heard.start as usize].start,
                    s.heard.duration,
                    s.label().key.name(),
                    s.label().figure()
                )
            };
            println!(
                "{} {} | before {:?} | {:?} end {}",
                h.label.key.name(),
                h.label.figure(),
                segs.iter().rev().take(3).map(show).collect::<Vec<_>>(),
                h.cadences_now()
                    .map(|c| format!("{} {}", c.kind.abbreviation(), c.key.name()))
                    .collect::<Vec<_>>(),
                h.ends_phrase
            );
            if segs.last().unwrap().heard.start as usize == at {
                for w in
                    ways_on((&heard, &pool, &config.offers), (h.hypothesis, segs.iter().rev().nth(1)), 2.0)
                {
                    println!("      {:?}", w.iter().map(show).collect::<Vec<_>>());
                    let mut all = segs[..segs.len() - 1].to_vec();
                    all.extend(w.iter().copied());
                    let endings = harmo::readers::cadence::reader::arrivals_in(&all, heard.slices(), 2.0);
                    let m = harmo::readers::cadence::detector::Moment {
                        segments: &all,
                        index: segs.len() - 1,
                        slices: heard.slices(),
                        heard_until: f64::INFINITY,
                        endings: &endings,
                    };
                    match harmo::readers::cadence::detector::judge(&m) {
                        Ok(j) => println!("        = {}", j.kind.abbreviation()),
                        Err(f) => println!("        x {} {}", f.rule, f.found),
                    }
                    println!(
                        "        arrivals {:?}",
                        endings
                            .iter()
                            .rev()
                            .take(3)
                            .map(|a| (p.slices[a.slice].start, a.kind))
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
    }
}
