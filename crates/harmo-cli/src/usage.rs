//! The usage text that `harmo --help` prints.

pub const USAGE: &str = "usage:
  harmo analyze <score.mxl|musicxml> [--json]
  harmo view <score.mxl|musicxml> --out PAGE.html [--verovio PATH|URL] [--title TEXT] [--expert] [--bars N]
  harmo explain <score.mxl|musicxml> MEASURE.BEAT [--reading TEXT] [--sources] [--code] [--path]
  harmo bench [--set NAME]... [--label TEXT] [--compare RUN.json] [--limit N] [--cadences] [--calibration] [--detail] [--frames FILE.tsv] [--checks-json FILE]
  harmo compare-runs BEFORE.json [AFTER.json] [--piece TEXT] [--effect NAME] [--limit N] [--json]
    (AFTER is runs/latest.json by default)
  harmo differences [--set NAME]... [--ranked-first] [--compare FILE] [--json] [--places N] [--limit N]
  harmo results [--out FILE] [--limit N]
  harmo sweep <sweep.json> [--limit N]
  harmo inspect <piece-id> [--analyst NAME]
  harmo notes <score> <first-measure> [<last-measure>] [--hearing [--moves-alone N] [--offer-lag QUARTERS]]
  harmo probe-fit [--set NAME]... [--oracle-weight X] [--cost X] [--regions]
  harmo probe-cadences [--set NAME]... [--lone]
  harmo probe-lost [--set NAME]... [--facts|--causes [--limit N]]
  harmo probe-both-chords [--set NAME]... [--json]
  harmo probe-layer-offers [--set NAME]...
  harmo probe-key-play [--set NAME]... [--sample N]
  harmo probe-hearing [--set NAME]... [--moves-alone N]... [--per-piece] [--sample N] [--offer-lag QUARTERS]
  harmo probe-key-signs [--set NAME]... [--sample N [--seed N]]
  harmo probe-nonchord-tones [--set NAME]... [--sample N [--seed N]]
  harmo probe-recovery [--set NAME]...
  harmo probe-ranked-low [--set NAME]... [--contrast [--form FILE]]
  harmo practical-sample [--set NAME]... [--count N] [--seed N] [--trials | --alternatives [--only RULE]] | --at PLACES.json
  harmo labelfit [--set NAME]... [--piece TEXT [--measures A-B]] [--min-gain FRAMES] [--top N] [--json]
  harmo rules
common options: --data DIR (default: data) --pieces FILE (only the pieces whose ids it lists, one to a line)
  --beam N --beam-margin X --each-key 0|1 --chord-hypotheses N --candidates N
  --offer-count N --offer-margin X --offer-lag QUARTERS
  --settled-lag QUARTERS (bench: how long after each moment the readings offered are judged for the
    figures that decide whether a change is kept, 8 by default)
  --key-offer-margin X --chord-offer-margin X --numeral-offer-margin X (the margins of readings
    offered one layer at a time) --interpretive-margin X (the margin within which another
    reading marks a span as open to interpretation)
  --offer-delays (bench: also measure how soon each expert reading is first offered, saved in the run)
  --calibration (bench: also measure how often a reading below the best is an expert's, by its score gap, saved in the run)
  --timing-tolerance QUARTERS (how far the timing equivalence looks for a shifted label)
  --detail-limit QUARTERS (the longest brief chord that the level-of-detail equivalence credits)
  --pivot-limit QUARTERS (the farthest apart two readings may write one change of key for the pivot equivalence)
  --without-equivalence NAME (repeatable: leave one of the equivalences out, such as bass)
  --weights FILE, --params FILE: JSON objects of rule weights by rule id and of rule
    parameters by <rule id>.<parameter name> (listed by harmo rules)
set aliases: test (AugmentedNet test split), dev (AugmentedNet validation split),
  tune (every piece outside the test split), each with its per-corpus subsets";
