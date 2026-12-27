//! The usage text that `harmo --help` prints.

pub const USAGE: &str = "usage:
  harmo analyze <score.mxl|musicxml> [--json]
  harmo view <score.mxl|musicxml> --out PAGE.html [--verovio PATH|URL] [--title TEXT] [--expert] [--bars N]
  harmo explain <score.mxl|musicxml> MEASURE.BEAT [--reading TEXT]... [--sources] [--code] [--trace]
  harmo table <score.mxl|musicxml> [MEASURE.BEAT] [--reading TEXT]... [--all] [--json]
  harmo bench [--set NAME]... [--label TEXT] [--compare RUN.json] [--beside RUN.json] [--limit N] [--cadences] [--detail] [--judged] [--frames FILE.tsv]
  harmo compare-runs BEFORE.json [AFTER.json] [--two-bars] [--piece TEXT] [--effect NAME] [--limit N] [--json]
    (AFTER is runs/latest.json by default)
  harmo judged [RUN.json] [--two-bars] [--piece TEXT] [--kind TEXT] [--limit N] [--json]
    (the readings that blind judges found wrong and the run, runs/latest.json by default, still offers)
  harmo doubtful [RUN.json] [--set NAME]... [--piece TEXT] [--two-bars] [--limit N] [--json]
    (the rules that let in the doubtful readings the run offers, and what is wrong with their keys and chords)
  harmo differences [--set NAME]... [--two-bars] [--ranked-first] [--compare FILE] [--json] [--places N] [--limit N]
  harmo invariance [--set NAME]... [--check transpose|cut|halve]... [--limit N] [--out FILE.json]
  harmo results [--out FILE] [--limit N]
  harmo sweep <sweep.json> [--limit N]
  harmo inspect <piece-id> [--analyst NAME] [--two-bars]
  harmo notes <score> <first-measure> [<last-measure>] [--texture [--offer-lag QUARTERS]]
  harmo probe-cadences [--set NAME]... [--lone]
  harmo probe-layer-offers [--set NAME]...
  harmo probe-added-keys [--set NAME]...
  harmo probe-drops --targets FILE [--set NAME]...
  harmo probe-accounts [--set NAME]... [--refused] [--gigabytes N]
  harmo probe-chord-grounds [--set NAME]...
  harmo probe-key-accounts [--set NAME]...
  harmo probe-key-play [--set NAME]... [--sample N]
  harmo probe-slices-again [--set NAME]...
  harmo probe-texture [--set NAME]... [--per-piece] [--sample N] [--offer-lag QUARTERS]
  harmo probe-key-signs [--set NAME]... [--sample N [--seed N]]
  harmo probe-nonchord-tones [--set NAME]... [--sample N [--seed N] [--test figure|listener]]
  harmo practical-sample [--set NAME]... [--count N] [--seed N] [--trials | --alternatives [--only RULE]] | --at PLACES.json
  harmo labelfit [--set NAME]... [--piece TEXT [--measures A-B]] [--min-gain FRAMES] [--top N] [--json]
  harmo rules
common options: --data DIR (default: data) --pieces FILE (only the pieces whose ids it lists, one to a line)
  --offer-lag QUARTERS (how long after each moment the readings offered at the time are read, 2 by default)
  --settled-lag QUARTERS (how long after each moment the readings offered count as settled, 8 by default: analyze
    and explain show them then, and bench judges them then as its second check)
  --two-bars (differences, compare-runs, inspect and the probes: judge the readings offered at the settled lag,
    as bench's second check does, and not at the end of the piece, as its main figures do)
  --judgements DIR (table, view, judged, doubtful and bench --judged: the folder of the rounds whose judges' verdicts they show,
    tools/practical by default)
  --offer-delays (measure how soon each expert reading is first offered, which bench always does)
  --timing-tolerance QUARTERS (how far the timing equivalence looks for a shifted label)
  --detail-limit QUARTERS (the longest brief chord that the level-of-detail equivalence credits)
  --pivot-limit QUARTERS (the farthest apart two readings may write one change of key for the pivot equivalence)
  --without-equivalence NAME (repeatable: leave one of the equivalences out, such as bass)
  --params FILE: a JSON object of rule switches by rule id (0 switches a rule off) and of rule
    parameters by <rule id>.<parameter name> (listed by harmo rules), and of settings by name
  --SETTING VALUE: any setting of the search, the offers or the judging, by the name a run records it under,
    with dashes for underscores (such as --offer-lag 4; listed in docs/commands.md)
set aliases: test (AugmentedNet test split), dev (AugmentedNet validation split),
  tune (every piece outside the test split), each with its per-corpus subsets";
